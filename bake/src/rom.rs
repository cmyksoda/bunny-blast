//! Chooses the tiles for a level and lays out every table and tile the way the cartridge holds them.

use crate::{geom::*, map::Map, paint, paint::*, sim, sim::*, strips, strips::Strips, tables::*, vq};
use rayon::prelude::*;
use std::collections::HashMap;
use std::fmt::Write;

pub const BANK: usize = 8192;

// PRG banks (8 KB)
pub const B_THETA: usize = 0; // 8 banks, one page per view angle
pub const B_STEPS: usize = 8;
pub const B_LOGS: usize = 9;
pub const B_BOARDS: usize = 10; // 2 banks by sideways scale: boards and their edges, hearts at 4 KB
pub const B_STRIPES: usize = 12; // the same: stripes, their edges at 4 KB
pub const B_STATES: usize = 14; // floors, floors with v mirrored, then both for ceilings
pub const B_HEARTS: usize = 18; // 6 banks
pub const B_EDGE: usize = 24;
pub const B_CODE: usize = 82;
pub const B_LEANS: usize = 82;
pub const B_SHAPES: usize = 112; // 6 banks: which shape a lean and a distance get
pub const B_STRIPS: usize = 118;
pub const B_STRIPS_END: usize = 126;
pub const B_FLAT: usize = 96; // 16 banks: floors, then ceilings, by view angle

// CHR banks (4 KB) inside each zone's 256 KB window; a zone is five rows of the view
pub const ZONES: usize = 4;
pub const C_MISC: usize = 0;
pub const C_WALL: usize = 1;
pub const C_EDGE: usize = C_WALL + WALL_BANKS;
/// Above the horizon, then below it
const EDGE_BANKS: [usize; 2] = [14, 20];
pub const C_HEART: usize = C_EDGE + EDGE_BANKS[0];
const HEART_BANKS: usize = 4;
const FLATS: [(usize, usize); 2] = [(C_HEART + HEART_BANKS, 21), (C_EDGE + EDGE_BANKS[1], 23)];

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
    pub report: String,
}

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

pub fn heart_place(dx: u8, y: i32) -> (usize, usize) {
    (dx as usize >> 2, (dx as usize & 3) << 6 | (y + 14) as usize)
}
pub const HEART_PAGES: usize = 10;
pub const HEARTS_A_BANK: usize = 32 / HEART_PAGES;
const _: () = assert!(B_HEARTS + (HEARTS.len() * SQUEEZE.len()).div_ceil(HEARTS_A_BANK) <= B_EDGE);
/// First page of a heart's tiles, from B_HEARTS on
fn heart_page(set: usize) -> usize {
    set / HEARTS_A_BANK * 32 + set % HEARTS_A_BANK * HEART_PAGES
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

type Uses = HashMap<Look, f32>;

/// Views from everywhere in the level, repeatable from run to run
fn spots(map: &Map) -> Vec<Pose> {
    (0..24 * 24 * 4)
        .flat_map(|i| {
            let (cx, cy, k) = (i % 24, i / 24 % 24, i / 576);
            let x = cx * 256 + [70, 200, 120, 160][k as usize];
            let y = cy * 256 + [90, 60, 190, 130][k as usize];
            let s = *map.sector(map.sector_at(x, y));
            (0..32).filter(move |_| !s.solid && s.lift == 0).map(move |a| {
                let bob = [0, 3, -3, 1][((a + i) % 4) as usize];
                let theta = (a * 8 + (i * 5 + k) % 8) as u8;
                Pose { x, y, theta, eye: s.floor + 41 + bob }
            })
        })
        .collect()
}

/// Counts whatever `keys` finds in those views, per thousand of them
fn count<K: Eq + std::hash::Hash + Send>(
    t: &Tables,
    map: &Map,
    keys: impl Fn(&Frame, &mut HashMap<K, f32>) + Sync,
) -> HashMap<K, f32> {
    let spots = spots(map);
    let mut all = spots
        .par_chunks(64)
        .map(|chunk| {
            let mut n = HashMap::new();
            chunk.iter().for_each(|p| keys(&sim::render(t, map, *p), &mut n));
            n
        })
        .reduce(HashMap::new, |mut a, b| {
            for (k, v) in b {
                *a.entry(k).or_default() += v;
            }
            a
        });
    all.values_mut().for_each(|v| *v *= 1000.0 / spots.len() as f32);
    all
}

/// How often each look shows up
fn uses(t: &Tables, map: &Map) -> Uses {
    count(t, map, |f, n| {
        for (look, _) in f.look.iter().zip(&f.drawn).filter(|l| *l.1) {
            *n.entry(*look).or_default() += 1.0;
        }
    })
}

/// Eight heights that stand for all those seen in the level
fn height_classes(map: &Map) -> [[f64; 8]; 2] {
    let rough = Tables::new([
        [10.0, 14.0, 20.0, 28.0, 40.0, 56.0, 80.0, 110.0],
        [10.0, 16.0, 24.0, 36.0, 52.0, 72.0, 96.0, 128.0],
    ]);
    let mut heights: [HashMap<u32, f32>; 2] = Default::default();
    let seen = count(&rough, map, |f, n| {
        for (at, lh) in f.lh.iter().enumerate().filter(|l| *l.1 > 0) {
            *n.entry((at < COLS * ROWS / 2, *lh as u32)).or_default() += 1.0;
        }
    });
    for ((ceil, lh), n) in seen {
        heights[ceil as usize].insert(lh, n);
    }
    heights.map(|h| {
        let mut list: Vec<(u32, f32)> = h.into_iter().collect();
        list.sort_by_key(|l| l.0);
        let items: Vec<Vec<f32>> = list.iter().map(|l| vec![l.0 as f32]).collect();
        let weight: Vec<f32> = list.iter().map(|l| l.1.sqrt()).collect();
        let (_, chosen, _) = vq::group(&items, &weight, 8);
        let mut out = [1000.0; 8];
        for (o, i) in out.iter_mut().zip(chosen) {
            *o = 2f64.powf((list[i].0 as f64 + LH_BIAS) / S_OCT);
        }
        out.sort_by(f64::total_cmp);
        out
    })
}

struct Build {
    rom: Rom,
    /// First PRG page not taken yet, from B_EDGE on
    next_page: usize,
}

pub fn build(map: &Map) -> Rom {
    let t = Tables::new(height_classes(map));
    let seen = uses(&t, map);
    let strips = strips::build(map, |each| {
        for mut p in spots(map) {
            p.eye = map.sector(map.sector_at(p.x, p.y)).floor + strips::EYE;
            each(&sim::render(&t, map, p), p);
        }
    });
    let mut b = Build {
        rom: Rom {
            t,
            prg: vec![0u8; 128 * BANK],
            chr: vec![0u8; 256 * 4096],
            sets: [vec![Set::default(); COMBOS * DISTS], vec![Set::default(); COMBOS * DISTS]],
            flat_bank: vec![0; 2 * ANGLES * 10 * 256],
            plain: vec![0; 2 * PLAIN_ROWS * 256],
            misc: Vec::new(),
            report: format!("{}\n", strips.report),
            strips,
        },
        next_page: B_EDGE * 32,
    };
    let _ = writeln!(b.rom.report, "heights {:.0?}", b.rom.t.heights);
    b.tables();
    b.walls();
    b.plain(&seen);
    b.flats(&seen);
    b.edges(&seen);
    b.hearts(&seen);
    let _ = writeln!(b.rom.report, "PRG banks to {}", b.next_page.div_ceil(32));
    assert!(b.next_page <= B_CODE * 32, "edges need {} pages too many", b.next_page - B_CODE * 32);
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
        let t = std::mem::replace(&mut self.rom.t, Tables::new([[1.0; 8]; 2]));
        self.put_prg(B_THETA, 0, &t.theta);
        // Six slope classes a page
        for (class, rows) in t.steps.chunks(STEP_ROWS).enumerate() {
            self.put_prg(B_STEPS, class / 6 * 256 + class % 6 * STEP_ROWS, rows);
        }
        self.put_prg(B_LOGS, 0, &t.logs);
        for half in 0..2 {
            let part = |v: &[u8], places: usize| v[half * 32 * places..][..32 * places].to_vec();
            // The plain tile's state is 8, and `wall` turns that one into this one.
            let boards = part(&t.boards, 64);
            let boards: Vec<u8> = boards
                .chunks(64)
                .flat_map(|side| {
                    let edges = side.iter().map(|b| (b >> 4) * DISTS as u8);
                    side.iter().map(|b| b & 15 ^ 8).chain(edges).collect::<Vec<_>>()
                })
                .collect();
            self.put_prg(B_BOARDS + half, 0, &boards);
            self.put_prg(B_BOARDS + half, 0x1000, &part(&t.hearts, 128));
            let stripes: Vec<u8> = part(&t.stripes, 128).iter().map(|s| s ^ 8).collect();
            let edges: Vec<u8> = part(&t.stripe_edges, 128).iter().map(|e| e * DISTS as u8).collect();
            self.put_prg(B_STRIPES + half, 0, &stripes);
            self.put_prg(B_STRIPES + half, 0x1000, &edges);
        }
        // u states sit in the high bits and are never mirrored, so both banks of a kind have them.
        for (i, page) in t.states.chunks(256).enumerate() {
            let (kind, spread, mirrored) = (i / 32, i / 2 % 16, i % 2);
            let bank = B_STATES + kind * 2;
            self.put_prg(bank + mirrored, (SPREADS + spread) * 256, page);
            if mirrored == 0 {
                let high: Vec<u8> = page.iter().map(|s| s << 4).collect();
                self.put_prg(bank, spread * 256, &high);
                self.put_prg(bank + 1, spread * 256, &high);
            }
        }
        self.rom.t = t;
    }

    /// Wall tiles need no choosing: the number is the haze level and the state.
    fn walls(&mut self) {
        for grade in 0..GRADES.len() {
            let bank = |f: &dyn Fn(usize, bool) -> Band| -> Vec<Tile> {
                (0..256).map(|n| paint::wall(f(n % 16, n < 16), n / 16, grade)).collect()
            };
            let boards = bank(&|s, near| paint::boards(s, near));
            let seams = bank(&|s, near| paint::seams(s, near));
            let wide = bank(&|s, _| paint::stripes(s));
            let narrow = bank(&|s, _| paint::stripes(s + 16));
            let kinds = [(W_BOARDS, boards), (W_STRIPES, wide), (W_NARROW, narrow), (W_SEAMS, seams)];
            for (kind, tiles) in kinds {
                self.put_tiles(0..ZONES, C_WALL + kind as usize + grade, &tiles);
            }
        }
    }

    fn plain(&mut self, seen: &Uses) {
        let mut items = Vec::new();
        let mut weight = Vec::new();
        for i in 0..2 * PLAIN_ROWS * 256 {
            let (ceil, row, lh) = (i / 256 >= PLAIN_ROWS, i / 256 % PLAIN_ROWS, i % 256);
            items.push(paint::plain(ceil, row, 2f64.powf((lh as f64 + LH_BIAS) / S_OCT)));
            let look = Look::Plain { ceil, row: row as u8, lh: lh as u8 };
            weight.push(seen.get(&look).copied().unwrap_or(0.0));
        }
        // Number 0 is pure haze.
        let (tiles, index, error) = vq::codebook(&items, &weight, PLAIN_TILES - 1);
        self.rom.misc = vec![[0; 64]];
        self.rom.misc.extend(tiles);
        self.rom.plain = index.iter().map(|i| i + 1).collect();
        let misc = self.rom.misc.clone();
        self.put_tiles(0..ZONES, C_MISC, &misc);
        let _ = writeln!(self.rom.report, "plain: {} tiles, error {error:.3}", self.rom.misc.len());
    }

    fn flats(&mut self, seen: &Uses) {
        let mut count: HashMap<usize, f32> = HashMap::new();
        for (look, n) in seen {
            if let Look::Flat { ceil, angle, row, place, at } = *look {
                // Bare tiles look right in any group.
                let n = if at & 15 == 0 || at >> 4 == 0 { n * 0.4 } else { *n };
                let i = flat_index(ceil, angle as usize, row as usize, place as usize);
                *count.entry(i).or_default() += n;
            }
        }
        for zone in 0..ZONES {
            let ceil = zone < 2;
            let rows = if zone == 0 || zone == 3 { 5..10 } else { PLAIN_ROWS..5 };
            let (bank, groups) = FLATS[!ceil as usize];
            let mut keys = Vec::new();
            for row in rows {
                for angle in 0..ANGLES {
                    for place in (0..256).filter(|p| VIEW.contains(&(p % 32))) {
                        keys.push((angle, row, place));
                    }
                }
            }
            let spots: Vec<Spot> =
                keys.iter().map(|&(a, r, p)| self.rom.t.spot(ceil, a, r, p)).collect();
            let weight: Vec<f32> = keys
                .iter()
                .map(|&(a, r, p)| count.get(&flat_index(ceil, a, r, p)).unwrap_or(&0.0) + 0.001)
                .map(|w| w.powf(0.75))
                .collect();
            let items: Vec<Vec<f32>> = spots
                .par_iter()
                .map(|s| {
                    let lay = s.lay();
                    let mut f = Vec::new();
                    let lines = [1, 3, 5, 6, 7, 8, 9, 10, 11, 13, 15];
                    let corners = [3, 6, 8, 10, 13];
                    if ceil {
                        for a in corners {
                            for b in corners {
                                vq::features(&s.tile(&lay, a, b), &mut f);
                            }
                        }
                    } else {
                        for a in lines {
                            vq::features(&s.tile(&lay, a, 0), &mut f);
                            vq::features(&s.tile(&lay, 0, a), &mut f);
                        }
                    }
                    f
                })
                .collect();
            let (group, chosen, error) = vq::group_cached(&items, &weight, groups);
            let tiles = items[0].len() as f32 / 128.0;
            let _ =
                writeln!(self.rom.report, "flats {zone}: {} groups, error {:.3}", chosen.len(), error / tiles);
            for (n, &i) in chosen.iter().enumerate() {
                let lay = spots[i].lay();
                let set: Vec<Tile> =
                    (0..256).into_par_iter().map(|ab| spots[i].tile(&lay, ab >> 4, ab & 15)).collect();
                self.put_tiles(zone..zone + 1, bank + n, &set);
            }
            for (&(a, r, p), g) in keys.iter().zip(group) {
                self.rom.flat_bank[flat_index(ceil, a, r, p)] = (bank + g) as u8;
            }
        }
    }

    fn edges(&mut self, seen: &Uses) {
        for low in [false, true] {
            let sets = COMBOS * DISTS;
            let mut count = vec![HashMap::<(u8, i8), f32>::new(); sets];
            for (look, n) in seen {
                if let Look::Edge { low: l, set, rise, y } = *look {
                    if l == low {
                        *count[set as usize].entry((rise, y)).or_default() += n;
                    }
                }
            }
            let total: Vec<f32> = count.iter().map(|c| c.values().sum()).collect();
            // Neighbors share a bank: the same trim, then the same distance.
            let family = |s: usize| match s / DISTS {
                5..=9 => 5,
                11..=20 => 11,
                21..=25 => 21,
                26.. => 26,
                c => c,
            };
            let mut used: Vec<usize> = (0..sets).filter(|&s| total[s] > 0.02).collect();
            used.sort_by_key(|&s| (family(s), s % DISTS, s));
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
                    let trim = (family(o) != family(s)) as usize * 100;
                    let kind = (o / DISTS != s / DISTS) as usize * 3;
                    trim + kind + (o % DISTS).abs_diff(s % DISTS)
                };
                let near = used.iter().filter(|&&o| set_pages(o) >= set_pages(s)).min_by_key(|&&o| far(o));
                self.rom.sets[low as usize][s] = self.rom.sets[low as usize][*near.unwrap()];
            }
        }
    }

    fn hearts(&mut self, seen: &Uses) {
        let sets = HEARTS.len() * SQUEEZE.len();
        for bank in 0..HEART_BANKS {
            let mine: Vec<usize> = (0..sets).filter(|s| [0, 0, 0, 1, 1, 2, 2, 3][s / 2] == bank).collect();
            let mut keys = Vec::new();
            let mut items = vec![];
            let mut weight = Vec::new();
            for &s in &mine {
                for dx in 0..=2 * HEART_LEFT as u8 + 8 {
                    for y in -14..50 {
                        keys.push((s, dx, y));
                        items.push(paint::heart_tile(s / 2, s % 2, dx as i32 - HEART_LEFT, y));
                        weight.push(0.0);
                    }
                }
            }
            for (look, n) in seen {
                if let Look::Heart { set, dx, y, .. } = *look {
                    if let Some(i) = keys.iter().position(|k| *k == (set as usize, dx, y as i32)) {
                        weight[i] += n;
                    }
                }
            }
            // Tiles without a trace of the heart become number 0: the wall stays as it is.
            let marked: Vec<usize> = (0..items.len()).filter(|&i| items[i].is_some()).collect();
            let some: Vec<Tile> = items.iter().flatten().copied().collect();
            let w: Vec<f32> = marked.iter().map(|&i| weight[i]).collect();
            let (tiles, index, error) = vq::codebook(&some, &w, 255);
            let _ = writeln!(self.rom.report, "hearts {bank}: {} tiles, error {error:.3}", tiles.len());
            let all: Vec<Tile> = [[2; 64]].into_iter().chain(tiles).collect();
            self.put_tiles(0..2, C_HEART + bank, &all);
            for (&i, tile) in marked.iter().zip(index) {
                let (s, dx, y) = keys[i];
                let (page, at) = heart_place(dx, y);
                let page = heart_page(s) + page;
                self.put_prg(B_HEARTS + page / 32, page % 32 * 256 + at, &[tile + 1]);
            }
        }
    }
}

/// CHR bank of a heart set
pub fn heart_bank(set: usize) -> u8 {
    (C_HEART + [0, 0, 0, 1, 1, 2, 2, 3][set / 2]) as u8
}

impl Rom {
    /// Tile number and CHR bank of a look at a row of the view
    pub fn tile(&self, look: Look) -> (u8, u8) {
        match look {
            Look::Haze => (0, C_MISC as u8),
            Look::Flat { ceil, angle, row, place, at } => {
                let i = flat_index(ceil, angle as usize, row as usize, place as usize);
                (at, self.flat_bank[i])
            }
            Look::Plain { ceil, row, lh } => {
                let i = (ceil as usize * PLAIN_ROWS + row as usize) * 256 + lh as usize;
                (self.plain[i], C_MISC as u8)
            }
            Look::Wall { bank, tile } => (tile, C_WALL as u8 + bank),
            Look::Edge { low, set, rise, y } => {
                let s = self.sets[low as usize][set as usize];
                let (page, at) = edge_place(rise as usize, y as i32);
                (self.prg[s.bank as usize * BANK + (s.page as usize + page) * 256 + at], s.chr)
            }
            Look::Heart { set, dx, y, bank, tile } => {
                let (page, at) = heart_place(dx, y as i32);
                let page = heart_page(set as usize) + page;
                match self.prg[(B_HEARTS + page / 32) * BANK + page % 32 * 256 + at] {
                    0 => (tile, C_WALL as u8 + bank),
                    n => (n, heart_bank(set as usize)),
                }
            }
        }
    }
}
