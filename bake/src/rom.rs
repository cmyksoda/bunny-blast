//! Chooses the tiles for a level and lays out every table and tile the way the cartridge holds
//! them.

use crate::{
    candy, candy::Candy, geom::*, map::Map, paint, paint::*, sim, sim::*, sky, sky::Sky, strips,
    strips::Strips, tables::*, vq,
};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

pub const BANK: usize = 8192;

// PRG banks (8 KB)
pub const B_THETA: usize = 0; // 8 banks, one page per view angle
pub const B_STEPS: usize = 8;
pub const B_LOGS: usize = 9;
pub const B_STATES: usize = 10; // of floors and ceilings, then those with v mirrored
pub const B_EDGE: usize = 12;
/// First bank after the edges'
const B_EDGE_END: usize = 21;
pub const B_LEANS: usize = 81;
pub const B_CODE: usize = 82;
pub const B_SHAPES: usize = 93; // 3 banks: where the shape of a lean and a distance is
pub const B_FLAT: usize = 96; // 16 banks: floors, then ceilings, by view angle

pub const B_SKY: usize = 123;
pub const B_CANDY: usize = 124; // 2 banks: tiles by place, then what leads there

/// Banks with the walls' tables
fn strip_banks() -> Vec<usize> {
    (B_EDGE_END..B_LEANS).chain(B_FLAT + 2 * ANGLES..B_SKY).collect()
}

// CHR banks (4 KB) inside each zone's 256 KB window; a zone is five rows of the view
pub const ZONES: usize = 4;
pub const C_MISC: usize = 0;
pub const C_WALL: usize = 1;
pub const C_EDGE: usize = 2;
/// Above the horizon, then below it
const EDGE_BANKS: [usize; 2] = [5, 6];
/// Floors and ceilings at odd heights
const C_FLAT: usize = 8;
const FLAT_BANKS: usize = 6;
/// Those at the usual one: a floor and the ceiling over it have the same numbers, and water is in
/// the same tiles of the banks with this bit.
const C_USUAL: usize = 16;
const USUAL_BANKS: usize = 16;
pub const TWIN: usize = 32;
const _: () = assert!(strips::LEANS <= (B_FLAT - B_SHAPES) * 16);
const _: () = assert!(C_EDGE + EDGE_BANKS[0] <= C_FLAT && C_EDGE + EDGE_BANKS[1] <= C_FLAT);

/// Banks for the walls' tiles in a zone, each followed by one for their mirror images: what is left
fn strip_pairs(zone: usize) -> Vec<usize> {
    let rest = if zone < 2 { C_SKY + SKY_BANKS..C_SPRITES } else { C_SKY..C_USUAL + TWIN };
    (C_FLAT + FLAT_BANKS..C_USUAL).chain(rest).step_by(2).collect()
}

/// Candy stripes, the same in all zones
const C_CANDY: usize = TWIN + 2;
const CANDY_BANKS: usize = 6;
/// The sky, in the two upper zones
const C_SKY: usize = C_CANDY + CANDY_BANKS;
const SKY_BANKS: usize = 4;

/// Banks nothing in the view uses, at the end of the first two windows
pub const C_SPRITES: usize = 60;
pub const C_TITLE: usize = 64 + 60;

/// First row of the view as a page of the compose buffer; rows are kept in this form.
pub const ROW0: usize = 0x60;

/// Tiles by the horizon kept in the misc bank
const PLAIN_TILES: usize = 48;

pub const PATTERN_ROWS: std::ops::Range<usize> = PLAIN_ROWS..10;

/// Where a set of edges lives
#[derive(Clone, Copy, Default, Debug)]
pub struct Set {
    pub bank: u8,
    pub page: u8,
    pub chr: u8,
}

pub struct Rom {
    pub t: Tables,
    pub prg: Vec<u8>,
    pub chr: Vec<u8>,
    /// By [below the horizon][set]
    pub sets: [Vec<Set>; 2],
    /// CHR bank by [ceiling][angle][row][place]
    pub flat_bank: Vec<u8>,
    /// Tile by [ceiling][row][log height]
    pub plain: Vec<u8>,
    /// First tiles of the misc bank; the art comes after them.
    pub misc: Vec<Tile>,
    pub strips: Strips,
    pub candy: Candy,
    pub sky: Sky,
    pub report: String,
}

/// Kinds of edges times their distances
pub const SETS: usize = TRIMS.len() * DISTS;

/// Index of an edge's tile in its set's pages, and the page
pub fn edge_place(rise: usize, y: i32) -> (usize, usize) {
    if rise.abs_diff(LEVEL) <= GENTLE {
        let col = rise + 8 - LEVEL;
        (col >> 3, (col & 7) << 5 | (y + 10) as usize)
    } else {
        let size = rise.abs_diff(LEVEL) - GENTLE - 1;
        let col = if rise < LEVEL { size } else { size + 10 };
        (2 + (col >> 2), (col & 3) << 6 | (y + 28) as usize)
    }
}

fn set_pages(set: usize) -> usize {
    if set % DISTS < FAR_DIST {
        7
    } else {
        2
    }
}

pub fn flat_index(ceil: bool, angle: usize, row: usize, place: usize) -> usize {
    ((ceil as usize * ANGLES + angle) * 10 + row) * 256 + place
}

/// A tile's zone of the view by its row
pub fn zone(row: usize) -> usize {
    row / (ROWS / ZONES)
}

pub fn put_tile(chr: &mut [u8], bank: usize, n: usize, tile: &[u8]) {
    let at = bank * 4096 + n * 16;
    chr[at..at + 16].fill(0);
    for y in 0..8 {
        for x in 0..8 {
            let c = tile[y * 8 + x];
            chr[at + y] |= (c & 1) << (7 - x);
            chr[at + y + 8] |= (c >> 1) << (7 - x);
        }
    }
}

type Uses = BTreeMap<Look, f32>;

/// Views from everywhere in the level, repeatable from run to run
fn spots(map: &Map) -> Vec<Pose> {
    (0..24 * 24 * 4)
        .flat_map(|i| {
            let (cx, cy, k) = (i % 24, i / 24 % 24, i / 576);
            let x = cx * 256 + [70, 200, 120, 160][k as usize];
            let y = cy * 256 + [90, 60, 190, 130][k as usize];
            let s = *map.sector(map.sector_at(x, y));
            (0..32).filter(move |_| !s.solid && s.lift == 0).map(move |a| {
                let theta = (a * 8 + (i * 5 + k) % 8) as u8;
                Pose { x, y, theta, eye: s.eye() }
            })
        })
        .collect()
}

/// Counts whatever `keys` finds in those views, per thousand of them. In order, so that sums of it
/// come out the same in every run.
fn count<K: Ord + std::hash::Hash + Send>(
    t: &Tables,
    map: &Map,
    strips: Option<&Strips>,
    keys: impl Fn(&Frame, &mut HashMap<K, f32>) + Sync,
) -> BTreeMap<K, f32> {
    let spots = spots(map);
    let mut all = spots
        .par_chunks(64)
        .map(|chunk| {
            let mut n = HashMap::new();
            chunk.iter().for_each(|p| keys(&sim::render(t, map, *p, strips), &mut n));
            n
        })
        .reduce(HashMap::new, |mut a, b| {
            for (k, v) in b {
                *a.entry(k).or_default() += v;
            }
            a
        });
    all.values_mut().for_each(|v| *v *= 1000.0 / spots.len() as f32);
    all.into_iter().collect()
}

/// How often each look shows up
fn uses(t: &Tables, map: &Map, strips: &Strips) -> Uses {
    count(t, map, Some(strips), |f, n| {
        for (look, _) in f.look.iter().zip(&f.drawn).filter(|l| *l.1) {
            *n.entry(*look).or_default() += 1.0;
        }
    })
}

/// Eight heights that stand for all those seen in the level, from the eye up or down
fn height_classes(map: &Map) -> [f64; 8] {
    let rough = Tables::new([10.0, 16.0, 24.0, 32.0, 48.0, 68.0, 92.0, 128.0]);
    let seen = count(&rough, map, None, |f, n| {
        for lh in f.lh.iter().filter(|l| **l > 0 && **l as i32 != log_h(strips::EYE)) {
            *n.entry(*lh as u32).or_default() += 1.0;
        }
    });
    let (list, weight): (Vec<u32>, Vec<f32>) =
        seen.into_iter().map(|(lh, n)| (lh, n.sqrt())).unzip();
    let items: Vec<Vec<f32>> = list.iter().map(|lh| vec![*lh as f32]).collect();
    let mut out = [1000.0; 8];
    out[USUAL] = strips::EYE as f64;
    if items.is_empty() {
        return out;
    }
    let (_, chosen, _) = vq::group(&items, &weight, USUAL);
    for (o, i) in out.iter_mut().zip(chosen) {
        *o = 2f64.powf((list[i] as f64 + LH_BIAS) / S_OCT);
    }
    out[..USUAL].sort_by(f64::total_cmp);
    out
}

struct Build {
    rom: Rom,
    /// First PRG page not taken yet, from B_EDGE on
    next_page: usize,
}

pub fn build(map: &Map) -> Rom {
    let t = Tables::new(height_classes(map));
    let walls = count(&t, map, None, |f, n| {
        for (col, wall) in f.strip.iter().enumerate() {
            if let Some((s, turn)) = wall {
                *n.entry((*s, *turn, col as u8)).or_default() += 1.0;
            }
        }
    });
    let strips = strips::build(&walls, strip_banks().len(), &std::array::from_fn(strip_pairs));
    let seen = uses(&t, map, &strips);
    let mut b = Build {
        rom: Rom {
            t,
            prg: vec![0u8; 128 * BANK],
            chr: vec![0u8; 256 * 4096],
            sets: [vec![Set::default(); SETS], vec![Set::default(); SETS]],
            flat_bank: vec![0; 2 * ANGLES * 10 * 256],
            plain: vec![0; 2 * PLAIN_ROWS * 256],
            misc: Vec::new(),
            report: strips.report.clone(),
            strips,
            candy: Candy::default(),
            sky: Sky::default(),
        },
        next_page: B_EDGE * 32,
    };
    let _ = writeln!(b.rom.report, "heights {:.0?}", b.rom.t.heights);
    b.tables();
    b.walls();
    b.strips();
    b.candy(&seen);
    if let Some(outside) = map.sectors.iter().find(|s| s.outside()) {
        b.sky(outside.ceil_mat.pal);
    }
    b.plain(&seen);
    b.flats(&seen);
    b.edges(&seen);
    let _ = writeln!(b.rom.report, "PRG banks to {}", b.next_page.div_ceil(32));
    assert!(
        b.next_page <= B_EDGE_END * 32,
        "edges need {} pages too many",
        b.next_page - B_EDGE_END * 32
    );
    b.rom
}

impl Build {
    fn put_prg(&mut self, bank: usize, at: usize, data: &[u8]) {
        self.rom.prg[bank * BANK + at..][..data.len()].copy_from_slice(data);
    }

    fn put_tiles(&mut self, zones: std::ops::Range<usize>, bank: usize, tiles: &[Tile]) {
        for z in zones {
            for (n, t) in tiles.iter().enumerate() {
                put_tile(&mut self.rom.chr, z * 64 + bank, n, t);
            }
        }
    }

    fn tables(&mut self) {
        let t = std::mem::replace(&mut self.rom.t, Tables::new([1.0; 8]));
        self.put_prg(B_THETA, 0, &t.theta);
        // Six slope classes a page
        for (class, rows) in t.steps.chunks(STEP_ROWS).enumerate() {
            self.put_prg(B_STEPS, class / 6 * 256 + class % 6 * STEP_ROWS, rows);
        }
        self.put_prg(B_LOGS, 0, &t.logs);
        // u states sit in the high bits and are never mirrored, so both banks have them.
        for (i, page) in t.states.chunks(256).enumerate() {
            let (spread, mirrored) = (i / 2, i % 2);
            let bank = B_STATES;
            self.put_prg(bank + mirrored, (SPREADS + spread) * 256, page);
            if mirrored == 0 {
                let high: Vec<u8> = page.iter().map(|s| s << 4).collect();
                self.put_prg(bank, spread * 256, &high);
                self.put_prg(bank + 1, spread * 256, &high);
            }
        }
        self.rom.t = t;
    }

    /// Wall tiles need no choosing: the number is the haze's grade and level.
    fn walls(&mut self) {
        let tiles: Vec<Tile> =
            (0..GRADES.len() * LEVELS).map(|n| paint::wall(n % LEVELS, n / LEVELS)).collect();
        self.put_tiles(0..ZONES, C_WALL, &tiles);
    }

    fn strips(&mut self) {
        let strips = std::mem::take(&mut self.rom.strips);
        let banks = strip_banks();
        for (bank, data) in banks.iter().zip(strips.data.chunks(BANK)) {
            self.put_prg(*bank, 0, data);
        }
        self.put_prg(B_LEANS, 0, &strips.leans);
        let wide = self.rom.t.wide.clone();
        self.put_prg(B_LEANS, 0x1000, &wide);
        for (lean, shapes) in strips.shapes.iter().enumerate() {
            let (bank, page) = (B_SHAPES + lean / 16, lean % 16 * 256);
            let bytes = |f: &dyn Fn(usize) -> usize| {
                shapes.iter().map(|at| f(*at) as u8).collect::<Vec<_>>()
            };
            self.put_prg(bank, page, &bytes(&|at| at % 256));
            self.put_prg(bank, page + strips::DISTANCES, &bytes(&|at| 0xA0 | at % BANK / 256));
            self.put_prg(bank, page + 0x1000, &bytes(&|at| 0x80 | banks[at / BANK]));
        }
        for (zone, tiles) in strips.tiles.iter().enumerate() {
            for (bank, tiles) in strip_pairs(zone).into_iter().zip(tiles.chunks(256)) {
                self.put_tiles(zone..zone + 1, bank, tiles);
                self.put_tiles(zone..zone + 1, bank + 1, &strips::mirrored(tiles));
            }
        }
        self.rom.strips = strips;
    }

    fn candy(&mut self, seen: &Uses) {
        let mut uses = BTreeMap::new();
        for (look, n) in seen {
            if let Look::Candy { width, haze, place } = *look {
                let key = (width as usize, haze as usize);
                uses.entry(key).or_insert_with(|| vec![0.0; candy::PLACES])[place as usize] += n;
            }
        }
        let banks: Vec<usize> = (C_CANDY..C_CANDY + CANDY_BANKS).collect();
        let stripes = Candy::build(&uses, &banks);
        for (bank, tiles) in banks.iter().zip(&stripes.tiles) {
            self.put_tiles(0..ZONES, *bank, tiles);
        }
        self.put_prg(B_CANDY, 0, &stripes.places);
        let haze: Vec<u8> = (0..256).map(|s| candy::haze_class(s) << 6).collect();
        self.put_prg(B_CANDY + 1, 0, &haze);
        // Half of the hazes each: where the tiles are, low and high, and their bank
        for (half, groups) in stripes.group.chunks(256).enumerate() {
            let at = 256 + half * 768;
            let list = |f: &dyn Fn(usize) -> usize| {
                groups.iter().map(|g| f(*g as usize) as u8).collect::<Vec<_>>()
            };
            self.put_prg(B_CANDY + 1, at, &list(&|g| g * candy::PLACES));
            self.put_prg(B_CANDY + 1, at + 256, &list(&|g| 0x80 + g * candy::PLACES / 256));
            self.put_prg(
                B_CANDY + 1,
                at + 512,
                &list(&|g| *stripes.bank.get(g).unwrap_or(&0) as usize),
            );
        }
        self.rom.report += &stripes.report;
        self.rom.candy = stripes;
    }

    fn sky(&mut self, pal: u8) {
        let banks: Vec<usize> = (C_SKY..C_SKY + SKY_BANKS).collect();
        let sky = Sky::build(&banks);
        for (zone, tiles) in sky.books.iter().enumerate() {
            for (bank, tiles) in banks.iter().zip(tiles.chunks(256)) {
                self.put_tiles(zone..zone + 1, *bank, tiles);
            }
        }
        // A page for each row: tiles, then banks, by a tile's first pixel within its width and place
        for i in 0..sky::TALL * sky::AROUND {
            let (row, at) = (i / sky::AROUND, i % sky::AROUND);
            let x = at / (sky::AROUND / 8) + at % (sky::AROUND / 8) * 8;
            let (tile, bank) = sky.find(row as u8, x as u8);
            self.put_prg(B_SKY, row * 256 + at, &[tile]);
            self.put_prg(B_SKY, (sky::TALL + row) * 256 + at, &[bank | pal << 6]);
        }
        self.rom.report += &sky.report;
        self.rom.sky = sky;
    }

    fn plain(&mut self, seen: &Uses) {
        let mut items = Vec::new();
        let mut weight = Vec::new();
        for i in 0..2 * PLAIN_ROWS * 256 {
            let (ceil, row, lh) = (i / 256 >= PLAIN_ROWS, i / 256 % PLAIN_ROWS, i % 256);
            items.push(paint::plain(ceil, false, row, 2f64.powf((lh as f64 + LH_BIAS) / S_OCT)));
            let used = |water| {
                seen.get(&Look::Plain { ceil, water, row: row as u8, lh: lh as u8 }).unwrap_or(&0.0)
            };
            weight.push(used(false) + used(true));
        }
        // Number 0 is pure haze.
        let (tiles, index, error) = vq::codebook(&items, &weight, PLAIN_TILES - 1);
        self.rom.misc = vec![[0; 64]];
        self.rom.misc.extend(tiles);
        self.rom.plain = index.iter().map(|i| i + 1).collect();
        let misc = self.rom.misc.clone();
        self.put_tiles(0..ZONES, C_MISC, &misc);
        for row in 0..PLAIN_ROWS {
            let n = self.rom.plain[row * 256 + log_h(strips::EYE) as usize] as usize;
            let tile = paint::plain(false, true, row, strips::EYE as f64);
            put_tile(&mut self.rom.chr, 2 * 64 + C_MISC + TWIN, n, &tile);
        }
        let _ = writeln!(self.rom.report, "plain: {} tiles, error {error:.3}", self.rom.misc.len());
    }

    fn flats(&mut self, seen: &Uses) {
        type Key = (usize, usize, usize);
        let mut count = vec![0.0f32; self.rom.flat_bank.len()];
        for (look, n) in seen {
            if let Look::Flat { ceil, angle, row, place, at, .. } = *look {
                // Bare tiles look right in any group.
                let n = if at & 15 > 13 && at >> 4 > 13 { n * 0.4 } else { *n };
                count[flat_index(ceil, angle as usize, row as usize, place as usize)] += n;
            }
        }
        let t = &self.rom.t;
        let spot =
            |ceil: bool, water: bool, (a, r, p): Key| Spot { water, ..t.spot(ceil, a, r, p) };
        // Along each axis alone, and corners
        let look = |spot: Spot| {
            let (lay, mut f) = (spot.lay(), Vec::new());
            for a in (0..16).step_by(2) {
                vq::features(&spot.tile(&lay, a, 15), &mut f);
                vq::features(&spot.tile(&lay, 15, a), &mut f);
            }
            for (a, b) in [(3, 3), (3, 10), (10, 3), (10, 10)] {
                vq::features(&spot.tile(&lay, a, b), &mut f);
            }
            f
        };
        let set = |spot: Spot| -> Vec<Tile> {
            let lay = spot.lay();
            (0..256).into_par_iter().map(|ab| spot.tile(&lay, ab >> 4, ab & 15)).collect()
        };
        let weight = |n: f32| (n + 0.001).powf(0.75);
        let mut sets: Vec<(usize, usize, Vec<Tile>)> = Vec::new();
        let mut found: Vec<(usize, usize)> = Vec::new();
        for (rows, floor, ceiling) in [(5..10, 3, 0), (PLAIN_ROWS..5, 2, 1)] {
            let keys = |classes: std::ops::Range<usize>| -> Vec<Key> {
                let places = classes
                    .filter(|c| t.heights[*c] < 1000.0)
                    .flat_map(|c| VIEW.map(move |col| c * 32 + col));
                let places: Vec<usize> = places.collect();
                rows.clone()
                    .flat_map(|r| (0..ANGLES).flat_map(move |a| [(a, r)]))
                    .flat_map(|(a, r)| places.iter().map(move |p| (a, r, *p)))
                    .collect()
            };
            let usual = keys(USUAL..USUAL + 1);
            let kinds =
                [(false, false, floor, 0), (true, false, ceiling, 0), (false, true, floor, TWIN)];
            let items: Vec<Vec<f32>> = usual
                .par_iter()
                .map(|k| {
                    kinds
                        .iter()
                        .flat_map(|(ceil, water, ..)| look(spot(*ceil, *water, *k)))
                        .collect()
                })
                .collect();
            let of = |ceil: bool, (a, r, p): Key| flat_index(ceil, a, r, p);
            let w: Vec<f32> =
                usual.iter().map(|k| weight(count[of(false, *k)] + count[of(true, *k)])).collect();
            let (group, chosen, error) = vq::group_cached(&items, &w, USUAL_BANKS);
            let size = items[0].len() as f32 / 128.0;
            let _ = write!(self.rom.report, "flats {floor}, {ceiling}: error {:.3}", error / size);
            for (n, i) in chosen.iter().enumerate() {
                sets.extend(kinds.map(|(ceil, water, zone, twin)| {
                    (zone, C_USUAL + n + twin, set(spot(ceil, water, usual[*i])))
                }));
            }
            for (k, g) in usual.iter().zip(group) {
                found.extend([false, true].map(|ceil| (of(ceil, *k), C_USUAL + g)));
            }

            // The others have banks of their own, but some look better in one of those.
            let odd = keys(0..USUAL);
            for (ceil, zone) in [(false, floor), (true, ceiling)] {
                if odd.is_empty() {
                    continue;
                }
                let items: Vec<Vec<f32>> =
                    odd.par_iter().map(|k| look(spot(ceil, false, *k))).collect();
                let w: Vec<f32> = odd.iter().map(|k| weight(count[of(ceil, *k)])).collect();
                let (_, own, _) = vq::group_cached(&items, &w, FLAT_BANKS);
                let shared = chosen.iter().map(|i| look(spot(ceil, false, usual[*i])));
                let books: Vec<(usize, Vec<f32>)> = (C_FLAT..)
                    .zip(own.iter().map(|i| items[*i].clone()))
                    .chain((C_USUAL..).zip(shared))
                    .collect();
                let mut error = 0.0;
                for ((k, item), w) in odd.iter().zip(&items).zip(&w) {
                    let far = books.iter().map(|b| (vq::dist(item, &b.1), b.0));
                    let (miss, bank) = far.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                    found.push((of(ceil, *k), bank));
                    error += miss * w;
                }
                sets.extend(
                    own.iter()
                        .enumerate()
                        .map(|(n, i)| (zone, C_FLAT + n, set(spot(ceil, false, odd[*i])))),
                );
                let mean = error / w.iter().sum::<f32>() / (items[0].len() as f32 / 128.0);
                let _ = write!(self.rom.report, "; at odd heights in {zone}: {mean:.3}");
            }
            self.rom.report.push('\n');
        }
        for (zone, bank, tiles) in sets {
            self.put_tiles(zone..zone + 1, bank, &tiles);
        }
        for (i, bank) in found {
            self.rom.flat_bank[i] = bank as u8;
        }
    }

    fn edges(&mut self, seen: &Uses) {
        for low in [false, true] {
            let sets = SETS;
            let mut count = vec![HashMap::<(u8, i8), f32>::new(); sets];
            for (look, n) in seen {
                if let Look::Edge { low: l, set, rise, y } = *look {
                    if l == low {
                        *count[set as usize].entry((rise, y)).or_default() += n;
                    }
                }
            }
            let total: Vec<f32> = count.iter().map(|c| c.values().sum()).collect();
            // Neighbors share a bank.
            let used: Vec<usize> = (0..sets).filter(|&s| total[s] > 0.02).collect();
            let need = |s: usize| (count[s].len() as f32).powf(0.6) * total[s].powf(0.35);
            let all: f32 = used.iter().map(|&s| need(s)).sum();
            let banks = EDGE_BANKS[low as usize];
            let mut lots: Vec<Vec<usize>> = vec![Vec::new(); banks];
            let mut so_far = 0.0;
            for &s in &used {
                let n = ((so_far + need(s) / 2.0) / all * banks as f32) as usize;
                lots[n.min(banks - 1)].push(s);
                so_far += need(s);
            }
            let made: Vec<_> = lots
                .par_iter()
                .map(|lot| {
                    let mut items = Vec::new();
                    let mut weight = Vec::new();
                    let mut keys = Vec::new();
                    for &s in lot {
                        for rise in 0..35usize {
                            let gentle = rise.abs_diff(LEVEL) <= GENTLE;
                            if !gentle && set_pages(s) == 2 {
                                continue;
                            }
                            for y in if gentle { -10..22 } else { -28..36 } {
                                keys.push((s, rise, y));
                                items.push(paint::edge(s / DISTS, s % DISTS, rise, y));
                                let n = count[s].get(&(rise as u8, y as i8));
                                weight.push(n.copied().unwrap_or(0.0));
                            }
                        }
                    }
                    (keys, vq::codebook(&items, &weight, 256))
                })
                .collect();
            let zones = if low { 2..4 } else { 0..2 };
            for (n, (lot, (keys, (tiles, index, error)))) in lots.iter().zip(made).enumerate() {
                if lot.is_empty() {
                    continue;
                }
                let _ = writeln!(
                    self.rom.report,
                    "edges {} {n}: sets {:?}, {} tiles, error {error:.3}",
                    if low { "low" } else { "high" },
                    lot.iter().map(|s| (s / DISTS, s % DISTS)).collect::<Vec<_>>(),
                    tiles.len()
                );
                self.put_tiles(zones.clone(), C_EDGE + n, &tiles);
                for &s in lot {
                    // A set's pages stay inside one 8 KB bank.
                    if self.next_page % 32 + set_pages(s) > 32 {
                        self.next_page = self.next_page.next_multiple_of(32);
                    }
                    self.rom.sets[low as usize][s] = Set {
                        bank: (self.next_page / 32) as u8,
                        page: (self.next_page % 32) as u8,
                        chr: (C_EDGE + n) as u8,
                    };
                    self.next_page += set_pages(s);
                }
                for ((s, rise, y), tile) in keys.into_iter().zip(index) {
                    let set = self.rom.sets[low as usize][s];
                    let (page, at) = edge_place(rise, y);
                    self.put_prg(set.bank as usize, (set.page as usize + page) * 256 + at, &[tile]);
                }
            }
            // Sets that never show borrow the nearest one that does and has all their pages.
            for s in (0..sets).filter(|&s| total[s] <= 0.02) {
                let far = |o: usize| {
                    (o / DISTS != s / DISTS) as usize * 3 + (o % DISTS).abs_diff(s % DISTS)
                };
                let near =
                    used.iter().filter(|&&o| set_pages(o) >= set_pages(s)).min_by_key(|&&o| far(o));
                self.rom.sets[low as usize][s] = self.rom.sets[low as usize][*near.unwrap()];
            }
        }
    }
}

impl Rom {
    /// Tile number and CHR bank of a look at a row of the view
    pub fn tile(&self, look: Look) -> (u8, u8) {
        match look {
            Look::Haze => (0, C_MISC as u8),
            Look::Flat { ceil, water, angle, row, place, at } => {
                let i = flat_index(ceil, angle as usize, row as usize, place as usize);
                (at, self.flat_bank[i] | (water as usize * TWIN) as u8)
            }
            Look::Plain { ceil, water, row, lh } => {
                let i = (ceil as usize * PLAIN_ROWS + row as usize) * 256 + lh as usize;
                (self.plain[i], (C_MISC + water as usize * TWIN) as u8)
            }
            Look::Wall { tile } => (tile, C_WALL as u8),
            Look::Candy { width, haze, place } => self.candy.find(width, haze, place),
            Look::Sky { row, x } => self.sky.find(row, x),
            Look::Strip { tile, bank, flip } => {
                let data = |at: u32| self.strips.data[at as usize];
                (data(tile), (data(bank) & 63) ^ flip as u8)
            }
            Look::Edge { low, set, rise, y } => {
                let s = self.sets[low as usize][set as usize];
                let (page, at) = edge_place(rise as usize, y as i32);
                (self.prg[s.bank as usize * BANK + (s.page as usize + page) * 256 + at], s.chr)
            }
        }
    }
}
