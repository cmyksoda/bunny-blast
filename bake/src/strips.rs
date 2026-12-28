//! Walls looked up a whole column of tiles at a time, by rounded distance, slope, and place.
//!
//! A shape is one way a wall can pass through a column. The cartridge holds the shapes seen most;
//! the others borrow the nearest one. Walls that fall to the left are mirror images of those that
//! fall to the right, so only one side is kept, and just half of a cell for walls seen straight on.

use crate::{decor, decor::DESIGNS, geom::*, paint, paint::Mix, paint::Tile, rom::BANK, vq};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fmt::Write;

/// Walls this tall, seen from this high over their floor, come from the tables.
pub const TALL: i32 = 96;
pub const EYE: i32 = TALL / 2;

/// Steps of distance between the horizon and a ceiling that just fits the view; nearer walls, which
/// take more room, get fewer. Then rounding of slope, of width, and of the place in pixels.
const NEAR: f64 = 70.0;
const FITS: f64 = 1.5;
const NEARER: f64 = 0.5;
const SLOPE: f64 = 1.1;
const WIDTH: f64 = 0.5;
const PLACE: f64 = 0.75;
/// Most places along a cell; walls seen straight on, which only take half the room, get twice as
/// many
const MOST: f64 = 80.0;
/// Leans the map to shapes has room for, two pages each
pub const LEANS: usize = 48;
/// Distances in a lean's pages
pub const DISTANCES: usize = 128;

/// Parts of a cell with palettes and tile banks of their own: beside the picture, its sides, its
/// middle
const PARTS: usize = 3;
/// Before a shape's tables: where its pictures begin and how wide they are, places a cell, the
/// shared place, bytes a place takes, its span * DESIGNS. The first byte of a place tells where its
/// part's palettes and banks start.
const HEAD: usize = 6;
/// Palette of tiles that show more of the floor or ceiling than of the wall. No design uses that
/// one.
pub const BESIDE: u8 = 2;
/// Turns it into 3, which one compare can tell from the others.
pub const PALETTE_FLIP: u8 = 1 << 6;

/// How a wall meets the view: slope and width class. Slopes are never negative.
type Lean = (u8, i8);
type Shape = (u8, Lean);

fn bend(k: f64) -> f64 {
    (1.0 + k * k * 0.6).sqrt().ln() + k * 0.6
}

fn unbend(v: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 60.0);
    for _ in 0..40 {
        let mid: f64 = (lo + hi) / 2.0;
        *(if bend(mid) < v { &mut lo } else { &mut hi }) = mid;
    }
    lo
}

/// The lean of walls along y in a column of the view, and whether they fall to the other side
fn lean(angle: usize, col: usize) -> (Lean, bool) {
    let k = col_dir(angle as u8, col).kx;
    let wide = ((1.0 - k * col_t(col)).powi(2) + k * k).sqrt();
    let slope = (bend(k.abs()) / SLOPE).round() as u8;
    ((slope, (wide.ln() / WIDTH).round() as i8), k < 0.0)
}

fn slope(l: Lean) -> f64 {
    unbend(l.0 as f64 * SLOPE)
}

fn near_class(s: usize) -> u8 {
    let q = FITS / z_of_s(s as f64);
    let steps = NEAR * if q < 1.0 { q } else { 1.0 + NEARER * q.ln() };
    steps.round().clamp(1.0, DISTANCES as f64 - 1.0) as u8
}

fn distance(near: u8) -> f64 {
    let q = near as f64 / NEAR;
    FITS / if q < 1.0 { q } else { ((q - 1.0) / NEARER).exp() }
}

/// How different two shapes look, in square pixels or so
fn apart(a: Shape, b: Shape) -> f64 {
    let spot = |s: Shape| [83.0 * s.0 as f64 / NEAR, 1.7 * slope(s.1), 4.0 * s.1 .1 as f64 * WIDTH];
    spot(a).iter().zip(spot(b)).map(|(a, b)| (a - b).powi(2)).sum()
}

/// Height units a pixel takes along the wall
fn width(s: Shape) -> f64 {
    distance(s.0) * 64.0 / FX * (s.1 .1 as f64 * WIDTH).exp()
}

/// Where a shape's pictures are, as places in 1/256 of a cell from its left end, and how many of
/// its tables' places a whole cell of them would have. Everything beside them shares one place, the
/// last.
#[derive(Clone, Copy)]
struct Places {
    from: usize,
    wide: usize,
    cell: usize,
    /// Those in the tables, without the shared one
    kept: usize,
}

/// A whole number of places to a column's width, so that neighbors always fit together, even where
/// a place is several pixels wide
fn places(s: Shape) -> Places {
    // What a column shows to either side of its middle
    let reach = 4.0 * width(s) / (1.0 - slope(s.1) * 4.0 / FX).max(0.2);
    let from = ((32.0 - decor::HALF - reach) * 4.0).floor().max(0.0) as usize;
    let straight = s.1 .0 == 0;
    let columns = 64.0 / width(s) / 8.0;
    let most = MOST / columns * if straight { 2.0 } else { 1.0 };
    let cell = ((columns * (8.0 / PLACE).round().min(most.floor()).max(1.0)).round() as usize)
        .clamp(1, 255);
    let wide = (256 - 2 * from).min(255);
    let half = if straight { 128 - from } else { wide };
    Places { from, wide, cell, kept: ((half - 1) * cell >> 8) + 1 }
}

/// Those in the tables
fn stored(s: Shape) -> usize {
    places(s).kept + 1
}

/// The middle of a place, in height units along the cell
fn middle(s: Shape, place: usize) -> f64 {
    let p = places(s);
    if place == p.kept {
        return if p.from > 0 { 0.0 } else { middle(s, p.kept - 1) };
    }
    (p.from as f64 + (place as f64 + 0.5) * 256.0 / p.cell as f64) / 4.0
}

fn parts(s: Shape) -> usize {
    if stored(s) < 8 {
        1
    } else {
        PARTS
    }
}

/// The part of a cell a place is in
fn part(s: Shape, place: usize) -> usize {
    match (middle(s, place) - 32.0).abs() {
        _ if parts(s) == 1 => 0,
        off if off < 10.0 => 2,
        _ if place < places(s).kept => 1,
        _ => 0,
    }
}

type Span = (usize, usize, usize);

/// First row of a shape's wall, and the one after its last
fn rows(s: Shape) -> (usize, usize) {
    let px = FY / 64.0 / distance(s.0) * (1.0 + slope(s.1) * 4.0 / FX);
    let row = |y: f64| (HORIZON as f64 + y) / 8.0;
    let top = row(-(TALL - EYE) as f64 * px).floor().max(0.0);
    (top as usize, row(EYE as f64 * px).ceil().min(ROWS as f64) as usize)
}

/// Bytes for a place
fn stride(top: usize, end: usize) -> usize {
    1 + end - top + (DESIGNS - 1) * (ROWS / 2 - top)
}

/// One tile of a shape, and its palette
fn tile(s: Shape, design: usize, row: usize, place: usize) -> (Tile, u8) {
    paint_tile(distance(s.0), slope(s.1), width(s), middle(s, place), design, row)
}

/// A tile of a wall: its distance and slope in the column's middle, height units a pixel takes
/// along it, and the place along its cell
fn paint_tile(z0: f64, k: f64, wide: f64, middle: f64, design: usize, row: usize) -> (Tile, u8) {
    const N: usize = 4;
    // Where a sample is on the wall, how far away, and pixels a unit takes there
    let at = |i: usize| {
        let (at, q) = (i / (N * N), i % (N * N));
        let x = (at % 8) as f64 + ((q % N) as f64 + 0.5) / N as f64 - 4.0;
        let y = (row * 8 + at / 8) as f64 + ((q / N) as f64 + 0.5) / N as f64 - HORIZON as f64;
        let g = (1.0 + k * x / FX).max(0.05);
        let px = FY / 64.0 / z0 * g;
        (middle + wide * x / g, EYE as f64 - y / px, z0 / g, px)
    };
    let samples = 64 * N * N;
    let on_wall = |v: f64| (0.0..=TALL as f64).contains(&v);
    let beside = (0..samples).filter(|i| !on_wall(at(*i).1)).count() * 2 > samples;
    // Only one side has its own color in this tile. What is on the other one takes the haze's.
    let foreign = |m: Mix| [m[0] + m[2], m[1], 0.0, m[3]];
    let pixel = decor::Pixel(wide.abs(), z0 * 64.0 / FY);
    let mut mix = [([0.0f64; 4], 0.0f64); 64];
    for i in 0..samples {
        let (u, v, z, px) = at(i);
        let m = if !on_wall(v) {
            paint::solid(if beside { 2 } else { 0 })
        } else if v.min(TALL as f64 - v) * px < 0.7 {
            paint::solid(3)
        } else {
            let m = decor::wall(design, u, v, TALL as f64, pixel);
            if beside {
                foreign(m)
            } else {
                m
            }
        };
        let n = i / (N * N);
        let sum = &mut mix[n];
        for (sum, v) in sum.0.iter_mut().zip(paint::tone(m, n % 8, n / 8)) {
            *sum += v;
        }
        sum.1 += paint::fog_at(z) / (N * N) as f64;
    }
    let mut out = [0; 64];
    for (i, (m, fog)) in mix.iter().enumerate() {
        out[i] = paint::pick(*m, *fog, i % 8, i / 8);
    }
    (out, if beside { BESIDE } else { decor::own(design) })
}

fn mirror(t: &Tile) -> Tile {
    std::array::from_fn(|i| t[i / 8 * 8 + 7 - i % 8])
}

/// Where a column's tiles, and their palettes and banks, are in the data
#[derive(Clone, Copy)]
pub struct Found {
    pub span: (usize, usize),
    tiles: usize,
    looks: usize,
    /// How far on the first and the other rows are, for this design
    upper: usize,
    pub flip: bool,
}

impl Found {
    /// Places of a row's tile and look
    pub fn row(&self, row: usize) -> (usize, usize) {
        let i = row - self.span.0;
        (self.tiles + i + if row < ROWS / 2 { self.upper } else { 0 }, self.looks + i)
    }
}

#[derive(Default)]
pub struct Strips {
    /// By angle (half a turn) and column: lean * 2, and whether it falls the other way
    pub leans: Vec<u8>,
    pub near: Vec<u8>,
    /// By lean and distance: where the shape's data is
    pub shapes: Vec<Vec<usize>>,
    /// A bank's worth of data at a time, no shape split
    pub data: Vec<u8>,
    /// By zone, the banks for walls that aren't mirrored
    pub tiles: Vec<Vec<Tile>>,
    /// First row, the one after the last, and parts; and which rows may show more floor or ceiling
    /// than wall
    pub spans: Vec<Span>,
    pub edges: Vec<Vec<bool>>,
    /// Leans of walls seen straight on
    pub straight: Vec<bool>,
    pub report: String,
}

/// `uses`: how often a scale, an angle (half a turn), and a column come together. `pairs`: numbers
/// of the banks for wall tiles by zone, each followed by one for their mirror images
pub fn build(uses: &BTreeMap<(u8, u8, u8), f32>, banks: usize, pairs: &[Vec<usize>; 4]) -> Strips {
    // The leans seen most; the others are rare enough to take the nearest one of those.
    let mut often: BTreeMap<Lean, f32> = BTreeMap::new();
    for ((_, a, c), n) in uses {
        *often.entry(lean(*a as usize, *c as usize).0).or_default() += *n;
    }
    let mut list: Vec<Lean> = often.keys().copied().collect();
    list.sort_by(|a, b| often[b].total_cmp(&often[a]).then(a.cmp(b)));
    let all = list.len();
    list.truncate(LEANS);
    let mut leans = vec![0u8; 128 * COLS];
    for a in 0..128 {
        for c in VIEW {
            let (l, other) = lean(a, c);
            let far = |o: Lean| apart((0, l), (0, o));
            let alike = (0..list.len()).filter(|n| (list[*n].0 == 0) == (l.0 == 0));
            let n = alike
                .min_by(|a, b| far(list[*a]).total_cmp(&far(list[*b])))
                .expect("a lean of both kinds");
            leans[a * COLS + c] = (n as u8) << 1 | (other && l.0 > 0) as u8;
        }
    }
    let near: Vec<u8> = (0..256).map(near_class).collect();
    let mut seen: BTreeMap<Shape, f32> = BTreeMap::new();
    for ((s, a, c), n) in uses {
        let l = leans[*a as usize * COLS + *c as usize] >> 1;
        *seen.entry((near[*s as usize], list[l as usize])).or_default() += *n;
    }

    // The most used shapes for their size
    let size = |s: Shape| {
        let (a, b) = rows(s);
        HEAD + parts(s) * DESIGNS * (b - a) + stored(s) * stride(a, b)
    };
    let mut order: Vec<(f32, Shape)> =
        seen.iter().map(|(s, n)| (n / size(*s) as f32, *s)).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut used = vec![0usize; banks];
    let mut kept: Vec<(Shape, usize)> = Vec::new();
    for (_, s) in order {
        if let Some(b) = (0..banks).find(|b| used[*b] + size(s) <= BANK) {
            kept.push((s, b * BANK + used[b]));
            used[b] += size(s);
        }
    }
    let nearest = |s: Shape| {
        let far = |o: Shape| apart(s, o);
        // Straight ones only have half of a cell.
        let alike = kept.iter().filter(|o| (o.0 .1 .0 == 0) == (s.1 .0 == 0));
        *alike.min_by(|a, b| far(a.0).total_cmp(&far(b.0))).expect("a shape of both kinds")
    };
    let shapes: Vec<Vec<usize>> = list
        .iter()
        .map(|l| (0..DISTANCES).map(|d| nearest((d.max(1) as u8, *l)).1).collect())
        .collect();
    let mut weight: BTreeMap<Shape, f32> = BTreeMap::new();
    let mut own = 0.0;
    for (s, n) in &seen {
        let k = nearest(*s).0;
        *weight.entry(k).or_default() += n;
        own += if k == *s { *n } else { 0.0 };
    }

    let mut out = Strips {
        leans,
        near,
        shapes,
        data: vec![0; banks * BANK],
        tiles: Vec::new(),
        spans: Vec::new(),
        edges: Vec::new(),
        straight: list.iter().map(|l| l.0 == 0).collect(),
        report: format!(
            "strips: {} of {all} leans, {} of {} shapes in {} KB, {:.0}% of wall columns find their own\n",
            list.len(),
            kept.len(),
            seen.len(),
            used.iter().sum::<usize>() / 1024,
            100.0 * own / seen.values().sum::<f32>()
        ),
    };
    for (s, at) in &kept {
        let (top, end) = rows(*s);
        let span = (top, end, parts(*s));
        let n = out.spans.iter().position(|o| *o == span).unwrap_or(out.spans.len());
        if n == out.spans.len() {
            out.spans.push(span);
            out.edges.push(vec![false; end - top]);
        }
        let tall = end - top;
        let p = places(*s);
        let head = [p.from, p.wide, p.cell, p.kept, stride(top, end), n * DESIGNS];
        out.data[*at..][..HEAD].copy_from_slice(&head.map(|v| v as u8));
        for place in 0..stored(*s) {
            let looks = parts(*s) * DESIGNS * tall;
            out.data[at + HEAD + looks + place * stride(top, end)] =
                (HEAD + part(*s, place) * DESIGNS * tall) as u8;
        }
    }
    for zone in 0..4 {
        out.zone(zone, &kept, &weight, &pairs[zone]);
    }
    out
}

/// Tiles that must share a bank: a row of a shape in one part of a cell
struct Group {
    at: usize,
    shape: Shape,
    /// None below the horizon, where all designs are alike
    design: Option<usize>,
    row: usize,
    part: usize,
    tiles: Vec<(usize, Tile)>,
    pal: u8,
}

impl Strips {
    fn zone(
        &mut self,
        zone: usize,
        kept: &[(Shape, usize)],
        weight: &BTreeMap<Shape, f32>,
        pairs: &[usize],
    ) {
        let groups: Vec<Group> = kept
            .par_iter()
            .flat_map_iter(|&(shape, at)| {
                let span = rows(shape);
                let mut list = Vec::new();
                for row in (span.0..span.1).filter(|r| r / (ROWS / 4) == zone) {
                    let designs = if row < ROWS / 2 { DESIGNS } else { 1 };
                    for d in 0..designs {
                        for part in 0..parts(shape) {
                            let mut pals = [0; 4];
                            let tiles: Vec<(usize, Tile)> = (0..stored(shape))
                                .filter(|p| self::part(shape, *p) == part)
                                .map(|p| {
                                    let (t, pal) = tile(shape, d, row, p);
                                    pals[pal as usize] += 1;
                                    (p, t)
                                })
                                .collect();
                            let pal = (0..4).max_by_key(|p| pals[*p as usize]).unwrap();
                            let design = (designs > 1).then_some(d);
                            if !tiles.is_empty() {
                                list.push(Group { at, shape, design, row, part, tiles, pal });
                            }
                        }
                    }
                }
                list
            })
            .collect();
        let lists: Vec<Vec<Tile>> =
            groups.iter().map(|g| g.tiles.iter().map(|t| t.1).collect()).collect();
        let w: Vec<f32> =
            groups.iter().map(|g| weight[&g.shape].max(0.01) / stored(g.shape) as f32).collect();
        let (bank, index, tiles, error) = vq::banks_cached(&lists, &w, pairs.len());
        let _ = writeln!(self.report, "strips {zone}: {} groups, error {error:.2}", groups.len());
        for ((g, bank), index) in groups.iter().zip(bank).zip(index) {
            let span = rows(g.shape);
            let (tall, i) = (span.1 - span.0, g.row - span.0);
            let head = g.at + HEAD;
            for d in 0..DESIGNS {
                if g.design.is_some_and(|o| o != d) {
                    continue;
                }
                // Below the horizon the first design was painted; the other one has its own color
                // there.
                let pal = if g.design.is_none() && g.pal != BESIDE { decor::own(d) } else { g.pal };
                self.data[head + (g.part * DESIGNS + d) * tall + i] =
                    (pal << 6 ^ PALETTE_FLIP) | pairs[bank as usize] as u8;
                self.edges[self.data[g.at + 5] as usize / DESIGNS][i] |= pal == BESIDE;
            }
            let looks = parts(g.shape) * DESIGNS * tall;
            let later = if g.design == Some(1) { tall } else { 0 };
            for ((place, _), n) in g.tiles.iter().zip(index) {
                self.data[head + looks + place * stride(span.0, span.1) + 1 + later + i] = n;
            }
        }
        self.tiles.push(tiles.concat());
    }

    /// The column of a wall at scale `s`, `u` along its cell
    pub fn find(&self, s: u8, angle: u8, col: usize, u: u8, design: usize) -> Found {
        let lean = self.leans[(angle & 127) as usize * COLS + col];
        let other = if self.straight[lean as usize >> 1] { u > 127 } else { lean & 1 != 0 };
        let u = if other { !u } else { u } as usize;
        let at = self.shapes[lean as usize >> 1][self.near[s as usize] as usize];
        let head = &self.data[at..];
        let [from, wide, cell, shared, stride, span] = std::array::from_fn(|i| head[i] as usize);
        let (top, end, parts) = self.spans[span / DESIGNS];
        let tall = end - top;
        let place = if u >= from && u - from < wide { (u - from) * cell >> 8 } else { shared };
        let tiles = HEAD + parts * DESIGNS * tall + place * stride;
        Found {
            span: (top, end),
            tiles: at + tiles + 1,
            looks: at + head[tiles] as usize + design * tall,
            upper: if design > 0 { tall } else { 0 },
            flip: other,
        }
    }

    /// The code that copies a column, for each span and design. Banks are mirrored by `flip`, which
    /// also turns the palettes back.
    pub fn code(&self, row0: usize) -> String {
        let mut out = String::from("; Generated by bake. Do not edit.\n");
        let mut names = Vec::new();
        for d in 0..DESIGNS {
            let _ = writeln!(out, ".segment \"COPIES{d}\"");
            for (n, &(a, b, parts)) in self.spans.iter().enumerate() {
                let tall = b - a;
                let tiles = HEAD + parts * DESIGNS * tall;
                let _ = write!(
                    out,
                    "strip_{n}_{d}:\n\tldy #{tiles}\n\tlda (tp),y\n\tclc\n\tadc shape\n\tsta ap\n\tlda shape+1\n\tadc #0\n\tsta ap+1\n"
                );
                for i in 0..tall {
                    let row = (row0 + a + i) * 256;
                    let upper = a + i < ROWS / 2;
                    let look = d * tall + i;
                    let tile = tiles + 1 + i + if d > 0 && upper { tall } else { 0 };
                    let _ = write!(
                        out,
                        "\tldy #{tile}\n\tlda (tp),y\n\tsta ${row:04X},x\n\tldy #{look}\n\tlda (ap),y\n"
                    );
                    if self.edges[n][i] {
                        let pal = if upper { "wceil" } else { "wfloor" };
                        let _ = write!(out, "\tcmp #$C0\n\tbcc :+\n\tand #$3F\n\tora {pal}\n:\n");
                    }
                    let _ = writeln!(out, "\teor flip\n\tsta ${:04X},x", row + 32);
                }
                let _ = writeln!(out, "\tjmp strip_flats");
                names.push((n, format!("strip_{n}_{d}"), row0 + a, row0 + b));
            }
        }
        // By span, then design
        names.sort_by_key(|n: &(usize, String, usize, usize)| n.0);
        let mut out = out + ".segment \"STRIPS\"\n";
        let mut table = |label: &str, f: &dyn Fn(&(usize, String, usize, usize)) -> String| {
            let _ = writeln!(
                out,
                "{label}:\n\t.byte {}",
                names.iter().map(f).collect::<Vec<_>>().join(",")
            );
        };
        table("strip_lo", &|n| format!("<{}", n.1));
        table("strip_hi", &|n| format!(">{}", n.1));
        table("strip_top", &|n| n.2.to_string());
        table("strip_end", &|n| n.3.to_string());
        // For walls that only show in part: place of the first tile and of the first palette, and
        // how much further on the rows over the horizon are
        let each = |f: &dyn Fn(Span, usize) -> usize| {
            let list = self.spans.iter().flat_map(|s| (0..DESIGNS).map(|d| f(*s, d).to_string()));
            list.collect::<Vec<_>>().join(",")
        };
        let first = each(&|(top, end, parts), _| HEAD + parts * DESIGNS * (end - top));
        let look = each(&|(top, end, _), d| d * (end - top));
        let upper = each(&|(top, end, _), d| if d > 0 { end - top } else { 0 });
        let _ = writeln!(out, "strip_first:\n\t.byte {first}\nstrip_look:\n\t.byte {look}\nstrip_upper:\n\t.byte {upper}");
        out
    }
}

/// Mirror images of a bank's tiles, for the bank after it
pub fn mirrored(tiles: &[Tile]) -> Vec<Tile> {
    tiles.iter().map(mirror).collect()
}
