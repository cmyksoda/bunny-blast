//! Walls looked up a whole column of tiles at a time, by rounded distance, slope, and place.

use crate::{geom::*, map::Map, rom::*, sim::*};
use std::collections::HashMap;

/// Walls this tall, seen from this high over their floor, come from the tables.
pub const TALL: i32 = 96;
pub const EYE: i32 = 41;
pub const DESIGNS: usize = 2;

/// Distances to an octave, and rounding of slope, of width, and of the place in pixels
const S: f64 = 16.0;
const K: f64 = 0.6;
const DU: f64 = 0.35;
const U: f64 = 2.0;
/// Places along a cell that are told apart. From 8 on, every eighth of the cell starts with one.
const PLACES: [usize; 7] = [1, 2, 4, 8, 16, 24, 32];
/// Distances in a page of the map to shapes
const NEAR: usize = 85;
/// The farthest one, as a power of two in cells
const FARTHEST: f64 = 3.5;

/// How the view meets a wall: slope and width class
type Lean = (i8, i8);
type Shape = (u8, Lean);

fn bend(k: f64) -> f64 {
    (1.0 + k * k * 0.6).sqrt().ln() + k * 0.6
}
fn unbend(v: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, 60.0);
    for _ in 0..40 {
        let mid: f64 = (lo + hi) / 2.0;
        if bend(mid) < v {
            lo = mid
        } else {
            hi = mid
        }
    }
    lo
}

fn lean(angle: usize, col: usize) -> Lean {
    let k = col_dir(angle as u8, col).kx;
    let wide = ((1.0 - k * col_t(col)).powi(2) + k * k).sqrt();
    let slope = (bend(k.abs()) / K).round().min(60.0) * k.signum();
    (slope as i8, (wide.ln() / DU).round().clamp(-30.0, 60.0) as i8)
}
fn slope(l: Lean) -> f64 {
    unbend(l.0.unsigned_abs() as f64 * K) * l.0.signum() as f64
}

/// Class of a distance by scale
fn near_class(s: usize) -> u8 {
    ((-z_of_s(s as f64).log2() + FARTHEST) * S).round().clamp(0.0, NEAR as f64 - 1.0) as u8
}
fn distance(near: u8) -> f64 {
    2f64.powf(FARTHEST - near as f64 / S)
}

fn places(s: &Shape) -> usize {
    let wide = distance(s.0) * 0.5 * (s.1 .1 as f64 * DU).exp();
    let want = 64.0 / wide / U;
    *PLACES.iter().min_by(|a, b| (**a as f64 / want).ln().abs().total_cmp(&(**b as f64 / want).ln().abs())).unwrap()
}

/// First row of a shape's wall, and the one after its last
fn rows(s: &Shape) -> (usize, usize) {
    let px = FY / 64.0 / distance(s.0) * (1.0 + slope(s.1).abs() * 4.0 / FX);
    let top = ((HORIZON as f64 - (TALL - EYE) as f64 * px) / 8.0).floor().max(0.0);
    let bot = ((HORIZON as f64 + EYE as f64 * px) / 8.0).ceil().min(ROWS as f64);
    (top as usize, bot as usize)
}

pub struct Strips {
    /// By angle (half a turn) and column
    pub leans: Vec<u8>,
    pub near: Vec<u8>,
    /// Pages of the map to shapes, by lean
    pub map: Vec<u8>,
    pub data: Vec<u8>,
    /// Row ranges
    pub spans: Vec<(usize, usize)>,
    pub report: String,
}

/// In a shape's data: places, bytes a place takes, its span * DESIGNS, where the palettes and banks
/// start for each of three parts of a cell
const HEAD: usize = 6;

pub fn build(map: &Map, views: impl Fn(&mut dyn FnMut(&Frame, Pose))) -> Strips {
    let _ = map;
    let mut list: Vec<Lean> = Vec::new();
    let mut leans = vec![0u8; 128 * 32];
    for a in 0..128 {
        for c in VIEW {
            let l = lean(a, c);
            let n = list.iter().position(|o| *o == l).unwrap_or(list.len());
            if n == list.len() {
                list.push(l);
            }
            leans[a * 32 + c] = n as u8;
        }
    }
    let near: Vec<u8> = (0..256).map(near_class).collect();
    let mut uses: HashMap<(u8, u8), u32> = HashMap::new();
    let (mut all, mut walls) = (0, 0);
    views(&mut |f: &Frame, p: Pose| {
        for c in VIEW {
            all += 1;
            if let Some((s, y_face)) = f.strip[c] {
                walls += 1;
                let turn = p.theta as usize + if y_face { 192 } else { 0 } & 127;
                *uses.entry((near[s as usize], leans[(turn & 127) * 32 + c])).or_default() += 1;
            }
        }
    });
    let shape = |k: &(u8, u8)| (k.0, list[k.1 as usize]);
    let size = |s: &Shape| {
        let (a, b) = rows(s);
        let up = 10 - a.min(10);
        HEAD + 3 * DESIGNS * (b - a) + places(s) * (up * DESIGNS + b - a - up)
    };
    let mut order: Vec<_> = uses.iter().map(|(k, n)| (*n as f64 / size(&shape(k)) as f64, *k)).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let banks = B_STRIPS_END - B_STRIPS;
    let mut used = vec![0usize; banks];
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut data = vec![0u8; banks * BANK];
    let mut kept: Vec<((u8, u8), usize)> = Vec::new();
    let mut direct = 0;
    for (_, k) in &order {
        let s = shape(k);
        let Some(bank) = (0..banks).find(|b| used[*b] + size(&s) <= BANK) else { continue };
        let at = bank * BANK + used[bank];
        used[bank] += size(&s);
        direct += uses[k];
        kept.push((*k, at));
        let span = rows(&s);
        let n = spans.iter().position(|o| *o == span).unwrap_or(spans.len());
        if n == spans.len() {
            spans.push(span);
        }
        let (tall, up) = (span.1 - span.0, 10 - span.0.min(10));
        let stride = up * DESIGNS + tall - up;
        let looks = HEAD + places(&s) * stride;
        data[at..at + 3].copy_from_slice(&[places(&s) as u8, stride as u8, (n * DESIGNS) as u8]);
        let _ = looks;
        for part in 0..3 {
            data[at + 3 + part] = (part * tall * DESIGNS) as u8;
        }
        // Stand-ins: tiles by place, so the picture shows what was looked up
        for v in &mut data[at + HEAD..at + HEAD + 3 * DESIGNS * tall] {
            *v = (crate::rom::C_WALL as u8 + W_BOARDS) | 1 << 6;
        }
        for u in 0..places(&s) {
            let from = at + HEAD + 3 * DESIGNS * tall + u * stride;
            for v in &mut data[from..from + stride] {
                *v = (u * 8 / places(&s) % 8 + 1) as u8;
            }
        }
    }
    let spot = |s: &Shape| [38.0 * s.0 as f64 / S, 1.7 * slope(s.1), 4.0 * s.1 .1 as f64 * DU];
    let mut pages = vec![0u8; list.len() * 256];
    for (l, page) in pages.chunks_mut(256).enumerate() {
        for d in 0..NEAR {
            let want = spot(&(d as u8, list[l]));
            let far = |k: &(u8, u8)| -> f64 { spot(&shape(k)).iter().zip(want).map(|(a, b)| (a - b).powi(2)).sum() };
            let at = kept.iter().min_by(|a, b| far(&a.0).total_cmp(&far(&b.0))).unwrap().1;
            page[d] = (at % BANK) as u8;
            page[NEAR + d] = (at % BANK >> 8) as u8 + 0xA0;
            page[NEAR * 2 + d] = (B_STRIPS + at / BANK) as u8 | 0x80;
        }
    }
    let report = format!(
        "strips: {} leans, {} of {} shapes kept, {:.0}% of the columns that use them find their own; {:.0}% of all columns; {} spans",
        list.len(),
        kept.len(),
        uses.len(),
        100.0 * direct as f64 / walls as f64,
        100.0 * walls as f64 / all as f64,
        spans.len()
    );
    Strips { leans, near, map: pages, data, spans, report }
}

/// The code that copies a column, for each span and design
pub fn code(s: &Strips) -> String {
    use std::fmt::Write;
    let mut out = String::from("; Generated by bake. Do not edit.\n");
    let mut names = Vec::new();
    for (n, &(a, b)) in s.spans.iter().enumerate() {
        let (tall, up) = (b - a, 10 - a.min(10));
        for d in 0..DESIGNS {
            let name = format!("strip_{n}_{d}");
            let _ = writeln!(out, "{name}:");
            for i in 0..tall {
                let row = ROW0 * 256 + (a + i) * 256;
                // A place holds the first design's upper rows, the lower ones, then the other's upper ones.
                let tile = HEAD + 3 * DESIGNS * tall + if d > 0 && i < up { tall + i } else { i };
                let look = HEAD + d * tall + i;
                let _ = writeln!(
                    out,
                    "\tldy #{tile}\n\tlda (tp),y\n\tsta ${row:04X},x\n\tldy #{look}\n\tlda (ap),y\n\tsta ${:04X},x",
                    row + 32
                );
            }
            let _ = writeln!(out, "\tjmp strip_flats");
            names.push((name, a, b));
        }
    }
    for (label, f) in [
        ("strip_lo", &(|n: &(String, usize, usize)| format!("<{}", n.0)) as &dyn Fn(&(String, usize, usize)) -> String),
        ("strip_hi", &|n| format!(">{}", n.0)),
        ("strip_top", &|n| format!("{}", ROW0 + n.1)),
        ("strip_end", &|n| format!("{}", ROW0 + n.2)),
    ] {
        let _ = writeln!(out, "{label}:\n\t.byte {}", names.iter().map(f).collect::<Vec<_>>().join(","));
    }
    out
}
