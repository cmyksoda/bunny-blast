//! Reference renderer: does on the PC what the console does, byte for byte.

use crate::{geom::*, map::*, paint, rom::*};

/// Surfaces no taller than this many pixels are left out.
pub const THIN: i32 = 3;
/// Steps and lintels at this fog level or hazier are drawn in one color.
pub const PLAIN_FOG: u8 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub x: i32,
    pub y: i32,
    pub theta: u8,
    pub eye: i32,
}

pub struct Frame {
    pub nt: [u8; COLS * ROWS],
    pub ex: [u8; COLS * ROWS],
    pub drawn: [bool; COLS * ROWS],
    /// Scale of the wall that ends each column, 0 if it ends in haze or on something nearer
    pub ends: [u8; COLS],
}

/// What a fill draws with; everything a column needs to know about one surface.
#[derive(Clone, Copy)]
enum Surf {
    Floor {
        lh: u8,
        pat: u8,
        pal: u8,
    },
    Ceil {
        lh: u8,
        pat: u8,
        pal: u8,
    },
    Wall {
        w: usize,
        s: u8,
        kv: usize,
        u: u8,
        pal: u8,
    },
    /// A step or lintel far enough away to skip its pattern
    Plain {
        fog: u8,
        pal: u8,
    },
    Haze,
}

impl Surf {
    fn is_wall(self) -> usize {
        matches!(self, Surf::Wall { .. } | Surf::Plain { .. }) as usize
    }
    fn pal(self) -> u8 {
        match self {
            Surf::Floor { pal, .. }
            | Surf::Ceil { pal, .. }
            | Surf::Wall { pal, .. }
            | Surf::Plain { pal, .. } => pal,
            Surf::Haze => 0,
        }
    }
}

/// An edge whose far side isn't known yet.
#[derive(Clone, Copy)]
struct Pend {
    surf: Surf,
    y: u8,
    lo: u8,
    hi: u8,
    step: u8,
    fog: u8,
}

struct Column<'a> {
    rom: &'a Rom,
    c: usize,
    th: &'a [u8],
    pose: Pose,
    frame: &'a mut Frame,
    bot_y: u8,
    bot_row: i32,
    bot: Option<Pend>,
    top_y: u8,
    top_row: i32,
    top: Option<Pend>,
}

/// S or a floor scale: a sum that must carry, since the second term is stored negative.
fn add_neg(a: u8, b: u8) -> Option<u8> {
    let s = a as u16 + b as u16;
    (s > 255).then_some(s as u8)
}

/// Which third of the screen a column is in, for the floor tiles.
pub fn side_class(c: usize) -> usize {
    ((col_t(c) + 1.0) * 1.5) as usize
}

impl Column<'_> {
    fn put(&mut self, row: i32, nt: u8, ex: u8) {
        let at = row as usize * COLS + self.c;
        self.frame.nt[at] = nt;
        self.frame.ex[at] = ex;
        self.frame.drawn[at] = true;
    }

    fn quarter(&self) -> usize {
        ((self.pose.theta as usize + 32) >> 6) & 3
    }

    fn flat_tile(&self, ceil: bool, pat: u8, lh: u8, row: i32) -> (u8, u8) {
        let r = if ceil { 9 - row } else { row - 10 } as usize;
        let page =
            if ceil { &self.rom.ceil_page } else { &self.rom.floor_page }[lh as usize] as usize;
        let th = ((self.pose.theta as usize + 32) & 63) * paint::TH_CLASSES / 64;
        let combo = th * paint::TC_CLASSES + side_class(self.c);
        let ex = (C_FLAT + combo) as u8 + pat * 16;
        if r < PLAIN_ROWS {
            return (self.rom.plain[r * 256 + lh as usize], ex);
        }
        let (px, py) = ((self.pose.x * 2) as u8, (self.pose.y * 2) as u8);
        let (pu, pv) = match self.quarter() {
            0 => (px, py),
            1 => (py, !px),
            2 => (!px, !py),
            _ => (!py, px),
        };
        let k = |axis: usize| {
            add_neg(self.rom.flat_log[lh as usize], self.th[axis + self.c]).unwrap_or(0) as usize
                + row_step(r)
        };
        let uv = (B_UV + (self.th[T_OCT + self.c] >> 7) as usize) * BANK;
        let u = self.rom.prg[uv + (pu as usize >> 4) * 256 + k(T_LU)];
        let v = self.rom.prg[uv + 0x1000 + (pv as usize >> 4) * 256 + k(T_LV)];
        let bank = if ceil { B_CEIL } else { B_FLOOR } + combo + pat as usize * PATTERN_STEP;
        (self.rom.prg[bank * BANK + (page - 0xA0 + r - PLAIN_ROWS) * 256 + (u | v) as usize], ex)
    }

    fn wall_tile(&self, w: usize, s: u8, kv: usize, u: u8, row: i32) -> (u8, u8) {
        let t = &self.rom.prg[(B_STRIP + kv / 4) * BANK..][..BANK];
        let ex = t[W_CHR + w];
        if w < 48 {
            return (t[W_STRIPE + w * 8 + (u as usize & 63) / 8], ex);
        }
        let strip = t[(kv % 4) * 2048 + (s as usize >> 2) * 32 + row as usize];
        let eye = (self.pose.eye as u8) << 3 ^ if u & 64 != 0 { 0x80 } else { 0 };
        let shift = if s >= 112 {
            2
        } else if s >= 64 {
            3
        } else {
            4
        };
        let page = t[W_PAGE + w] as usize - 0xA0 + ((u as usize & 63) >> shift);
        (
            self.rom.prg[(t[W_BANK + w] & 0x7F) as usize * BANK
                + page * 256
                + strip.wrapping_add(eye) as usize],
            ex,
        )
    }

    fn tile(&mut self, surf: Surf, row: i32) {
        let (nt, ex) = match surf {
            Surf::Floor { lh, pat, pal } => {
                let t = self.flat_tile(false, pat, lh, row);
                (t.0, t.1 | pal)
            }
            Surf::Ceil { lh, pat, pal } => {
                let t = self.flat_tile(true, pat, lh, row);
                (t.0, t.1 | pal)
            }
            Surf::Wall { w, s, kv, u, pal } => {
                let t = self.wall_tile(w, s, kv, u, row);
                (t.0, t.1 | pal)
            }
            Surf::Plain { fog, pal } => (fog, C_MISC as u8 | pal),
            Surf::Haze => (0, 0),
        };
        self.put(row, nt, ex);
    }

    fn edge(&mut self, above: Surf, below: Surf, p: Pend, row: i32) {
        let rel = p.y as i32 - row * 8;
        let idx = (p.step & 0xC0) as i32 + rel + 28;
        let pal = if idx & 32 != 0 { above.pal() } else { below.pal() };
        if p.fog as usize >= EDGE_FOGS {
            return self.put(row, 0, pal);
        }
        let pf = above.is_wall() * 8 + below.is_wall() * 4 + p.fog as usize;
        let nt = self.rom.prg[(B_EDGE + pf / 6) * BANK
            + (pf % 6) * 1280
            + (p.step & 15) as usize * 256
            + idx as usize];
        self.put(row, nt, (C_EDGE + pf / 2) as u8 | pal);
    }

    fn resolve_bot(&mut self, surf: Surf) {
        if let Some(p) = self.bot.take() {
            while self.bot_row >= (p.lo as i32).max(self.top_row) {
                self.edge(surf, p.surf, p, self.bot_row);
                self.bot_row -= 1;
            }
        }
    }

    fn resolve_top(&mut self, surf: Surf) {
        if let Some(p) = self.top.take() {
            while self.top_row <= (p.hi as i32).min(self.bot_row) {
                self.edge(p.surf, surf, p, self.top_row);
                self.top_row += 1;
            }
        }
    }

    fn pend(&self, surf: Surf, y: u8, k: usize, fog: u8) -> Pend {
        let page = &self.rom.prg[B_KAPPA * BANK + k * 256..][..256];
        let i = (y >> 1) as usize;
        Pend {
            surf,
            y,
            lo: page[i] - ROW0 as u8,
            hi: page[80 + i] - ROW0 as u8 - 1,
            step: page[160 + i],
            fog,
        }
    }

    fn fill_up(&mut self, surf: Surf, y: u8, k: usize, fog: u8) {
        self.resolve_bot(surf);
        let p = self.pend(surf, y.min(159), k, fog);
        while self.bot_row > p.hi as i32 && self.bot_row >= self.top_row {
            self.tile(surf, self.bot_row);
            self.bot_row -= 1;
        }
        self.bot_y = y;
        self.bot = Some(p);
    }

    fn fill_down(&mut self, surf: Surf, y: u8, k: usize, fog: u8) {
        self.resolve_top(surf);
        let y = y.min(159);
        let p = self.pend(surf, y, k, fog);
        while self.top_row < p.lo as i32 && self.top_row <= self.bot_row {
            self.tile(surf, self.top_row);
            self.top_row += 1;
        }
        self.top_y = y;
        self.top = Some(p);
    }

    fn lh(&self, rel: i32) -> u8 {
        self.rom.log_rel[(rel + 256) as usize]
    }

    /// Screen y of a height at scale `s`, whichever side of the eye it is on.
    fn project(&self, height: i32, s: u8) -> u8 {
        let rel = self.pose.eye - height;
        let t = |rel| s as usize + self.lh(rel) as usize;
        if rel > 0 {
            self.rom.exp_floor[t(rel)]
        } else {
            self.rom.exp_ceil[t(-rel)]
        }
    }

    /// Crossing from sector `cur` into `new`. Returns true when the column is finished.
    fn event(&mut self, map: &Map, cur: u8, new: u8, s: u8, k: usize, w: usize, u: u8) -> bool {
        let (a, b) = (*map.sector(cur), *map.sector(new));
        let fog = self.rom.fog_level[s as usize];
        let far = (s as usize) < S_FAR;
        let last = b.solid || far;
        let thin = if last { 0 } else { THIN };
        let wall = if far {
            Surf::Haze
        } else {
            Surf::Wall {
                w: b.riser.pat as usize * 48 + w,
                s: s.min(191),
                kv: (k & 16) >> 1 | (k & 15) >> 1,
                u,
                pal: b.riser.pal << 6,
            }
        };
        let step = if fog >= PLAIN_FOG { Surf::Plain { fog, pal: b.riser.pal << 6 } } else { wall };
        if last || (a.floor, a.floor_mat) != (b.floor, b.floor_mat) {
            let lh = self.lh(self.pose.eye - a.floor);
            let y = self.rom.exp_floor[s as usize + lh as usize];
            if lh != 0 && (y as i32) < self.bot_y as i32 - thin {
                self.fill_up(
                    Surf::Floor { lh, pat: a.floor_mat.pat, pal: a.floor_mat.pal << 6 },
                    y,
                    k,
                    fog,
                );
            }
            if last {
                self.resolve_bot(wall);
            } else if b.floor > a.floor {
                let y = self.project(b.floor, s);
                if (y as i32) < self.bot_y as i32 - THIN {
                    self.fill_up(step, y, k, fog);
                }
            }
        }
        if last || (a.ceil, a.ceil_mat) != (b.ceil, b.ceil_mat) {
            let lh = self.lh(a.ceil - self.pose.eye);
            let y = self.rom.exp_ceil[s as usize + lh as usize];
            if lh != 0 && y as i32 > self.top_y as i32 + thin {
                self.fill_down(
                    Surf::Ceil { lh, pat: a.ceil_mat.pat, pal: a.ceil_mat.pal << 6 },
                    y,
                    k,
                    fog,
                );
            }
            if last {
                self.resolve_top(wall);
            } else if b.ceil < a.ceil {
                let y = self.project(b.ceil, s);
                if y as i32 > self.top_y as i32 + THIN {
                    self.fill_down(step, y, k, fog);
                }
            }
        }
        if last {
            self.frame.ends[self.c] = if far { 0 } else { s };
            while self.top_row <= self.bot_row {
                self.tile(wall, self.top_row);
                self.top_row += 1;
            }
        }
        if !last && self.top_y >= self.bot_y {
            // Top and bottom met, so each is what the other's waiting edge was waiting for.
            if let (Some(top), Some(bot)) = (self.top, self.bot) {
                self.resolve_bot(top.surf);
                self.resolve_top(bot.surf);
            }
        }
        last || self.top_row > self.bot_row || self.top_y >= self.bot_y
    }
}

/// Where a ray meets a cut cell's line
#[derive(Clone, Copy)]
struct Hit {
    /// Distance from the cell's near edge along the ray's main axis, 0 to 255
    along: i32,
    pace: u8,
    /// The ray starts on the line's side with the smaller coordinate
    falling: bool,
    into: u8,
}

/// The sector a ray enters a cut cell in, and where it meets the line, if it does. `near` is its
/// place across at the cell's near edge, `m` how much of that it gains in this cell. A meeting
/// before `from` along is behind the ray's start.
fn meet(lie: &Lie, near: i32, m: i32, from: i32) -> (u8, Option<Hit>) {
    let past = near - lie.at;
    let falling = past < 0;
    let (here, beyond) = (lie.sides[!falling as usize], lie.sides[falling as usize]);
    if (lie.at, lie.run) == RISING && near + m > 255 {
        return (here, None);
    }
    let (loses, shift, factor) = closing(lie.run, m);
    let along = (past.abs() >> shift) * factor >> 8;
    if falling == loses || past.abs() >> shift > 255 || along > 255 {
        return (here, None);
    }
    let across = near + (m * along >> 8);
    if along < from || across < 0 && !lie.stays() {
        return (beyond, None);
    }
    let inside = across < 256 || lie.stays();
    (here, inside.then_some(Hit { along, pace: lie.pace, falling, into: beyond }))
}

pub fn render(rom: &Rom, map: &Map, pose: Pose) -> Frame {
    let mut frame = Frame { nt: [0; 640], ex: [0; 640], drawn: [false; 640], ends: [0; COLS] };
    let th = &rom.prg
        [(B_THETA + pose.theta as usize / 32) * BANK + (pose.theta as usize % 32) * 256..][..256];
    let scale =
        |n: usize, f: usize| if n < 13 { rom.prg[B_LOGS * BANK + (P_LX + n) * 256 + f] } else { 0 };
    for c in VIEW {
        let oct = th[T_OCT + c];
        let (neg_x, neg_y, y_major) = (oct & 1 != 0, oct & 2 != 0, oct & 4 != 0);
        let m = th[T_M + c] as i32;
        let toward = |p: i32, neg: bool| if neg { 255 - (p & 255) } else { p & 255 };
        let (fx, fy) = (toward(pose.x, neg_x), toward(pose.y, neg_y));
        let (fmaj, fmin) = if y_major { (fy, fx) } else { (fx, fy) };
        let (mut cx, mut cy) = (pose.x >> 8, pose.y >> 8);
        let cur = map.sector_at(pose.x, pose.y);
        let mut col = Column {
            rom,
            c,
            th,
            pose,
            frame: &mut frame,
            bot_y: 160,
            bot_row: ROWS as i32 - 1,
            bot: None,
            top_y: 0,
            top_row: 0,
            top: None,
        };
        // Screen-right orientation of u on x- and y-faces.
        let (flip_x, flip_y) = (neg_x, !neg_y);
        let mut acc = fmin + ((m * (255 - fmaj)) >> 8);
        let (mut n_maj, mut n_min) = (0usize, 0usize);
        let (maj_neg, min_neg) = if y_major { (neg_y, neg_x) } else { (neg_x, neg_y) };
        let mut window = if maj_neg { 23 } else { 0 } + if min_neg { 216 } else { 0 };
        // One face: x-face when `x_face`, at gridline n, u coordinate along the face.
        let cur_cell = std::cell::Cell::new(cur);
        // The slanted line of a cell, once the ray is known to meet it there
        let slant = |col: &mut Column, cut: &Cut, hit: Hit, n_maj: usize| -> bool {
            let turned = pose.theta.wrapping_sub(cut.normal) as usize;
            let th2 = &rom.prg[(B_THETA + turned / 32) * BANK + turned % 32 * 256..][..256];
            let back = fmaj - hit.along;
            let far = scale(n_maj - (back >= 0) as usize, (back & 255) as usize);
            let s = add_neg(far, th[if y_major { T_LY } else { T_LX } + c]).unwrap_or(0);
            let ratio = rom.prg[B_STRIP * BANK + W_RATIO + th2[T_LX + c] as usize] as usize;
            let w = ratio + (s.min(191) >> 4) as usize;
            let u = (hit.along * hit.pace as i32 >> 1) as u8;
            let flip = (neg_x == neg_y) == y_major;
            let u = if flip != hit.falling { !u } else { u };
            let new = hit.into;
            let done =
                col.event(map, cur_cell.get(), new, s, (th2[T_KX + c] - 0x80) as usize, w, u);
            cur_cell.set(new);
            done
        };
        // `near`: where the ray is across at the cell's near edge, inside it or not
        let cross = |col: &mut Column,
                     x_face: bool,
                     n: usize,
                     f: i32,
                     coord: i32,
                     near: i32,
                     n_maj: usize,
                     cx: i32,
                     cy: i32|
         -> bool {
            let mut new = map.at(cx, cy);
            let cur = cur_cell.get();
            let mut inside = None;
            if new >= CUT {
                let cut = &map.cuts[(new - CUT) as usize];
                let (first, hit) = meet(&cut.lie(oct & 7), near, m, 0);
                new = first;
                inside = hit.map(|h| (cut, h));
            }
            if new == cur {
                return inside.is_some_and(|(cut, hit)| slant(col, cut, hit, n_maj));
            }
            let (l, k, flip) = if x_face { (T_LX, T_KX, flip_x) } else { (T_LY, T_KY, flip_y) };
            let s = add_neg(scale(n, f as usize), th[l + c]).unwrap_or(0);
            let ratio = rom.prg[B_STRIP * BANK + W_RATIO + th[l + c] as usize] as usize;
            let w = ratio + (s.min(191) >> 4) as usize;
            let u = if flip { !(coord as u8) } else { coord as u8 };
            let done = col.event(map, cur, new, s, (th[k + c] - 0x80) as usize, w, u);
            cur_cell.set(new);
            done || inside.is_some_and(|(cut, hit)| slant(col, cut, hit, n_maj))
        };
        let home = map.at(cx, cy);
        if home >= CUT {
            let cut = &map.cuts[(home - CUT) as usize];
            let (_, hit) = meet(&cut.lie(oct & 7), acc - m, m, fmaj + 1);
            if hit.is_some_and(|hit| slant(&mut col, cut, hit, 0)) {
                continue;
            }
        }
        loop {
            if acc >= 256 {
                acc -= 256;
                window += if min_neg { -24 } else { 24 };
                if !(0..256).contains(&window) {
                    let k = th[if y_major { T_KX } else { T_KY } + c] - 0x80;
                    col.event(map, cur_cell.get(), 0, 0, k as usize, 0, 0);
                    break;
                }
                let back = acc * (65536 / m.max(1)).min(65535) >> 8;
                let along = |neg: bool| if neg { back } else { 255 - back };
                if y_major {
                    cx += if neg_x { -1 } else { 1 }
                } else {
                    cy += if neg_y { -1 } else { 1 }
                }
                let coord = along(if y_major { neg_y } else { neg_x });
                n_min += 1;
                if cross(&mut col, y_major, n_min - 1, fmin, coord, acc - m, n_maj, cx, cy) {
                    break;
                }
            }
            if y_major {
                cy += if neg_y { -1 } else { 1 }
            } else {
                cx += if neg_x { -1 } else { 1 }
            }
            let coord = if if y_major { neg_x } else { neg_y } { 255 - acc } else { acc };
            n_maj += 1;
            window += if maj_neg { -1 } else { 1 };
            if cross(&mut col, !y_major, n_maj - 1, fmaj, coord, acc, n_maj, cx, cy) {
                break;
            }
            acc += m;
        }
    }
    frame
}
