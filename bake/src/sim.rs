//! Reference renderer: does on the PC what the console does, tile for tile.

use crate::{geom::*, map::*, paint::*};

#[derive(Clone, Copy, Debug)]
pub struct Pose { pub x: i32, pub y: i32, pub theta: u8, pub eye: i32 }

#[derive(Clone, Copy, Debug)]
enum Surf {
    Floor(WallMat, i32),
    Ceil(WallMat, i32),
    Wall { mat: WallMat, s: i32, k: f64, u: i32, ld: i32 },
    Haze,
}

#[derive(Clone, Copy)]
struct Pend { surf: Surf, y: i32, d: i8, fog: u8 }

pub struct Frame { pub cells: Vec<(Key, u8)>, pub stats: Stats }

#[derive(Default, Clone, Copy, Debug)]
pub struct Stats { pub steps: u32, pub events: u32, pub edges: u32, pub wall: u32, pub flat: u32, pub haze: u32 }

struct Column<'a> {
    c: usize,
    dir: ColDir,
    pose: Pose,
    frame: &'a mut Frame,
    bot_y: i32,
    bot_row: i32,
    bot: Option<Pend>,
    top_y: i32,
    top_row: i32,
    top: Option<Pend>,
}

fn edge_rows(y: i32, d: i8) -> (i32, i32) {
    let half = EDGE_DELTAS[d.unsigned_abs() as usize] / 2.0;
    let lo = ((y as f64 - half - 1.0) / 8.0).floor() as i32;
    let hi = ((y as f64 + half - 0.01) / 8.0).floor() as i32;
    (lo, hi.max(lo))
}

fn nearest(list: &[f64], v: f64) -> usize {
    (0..list.len()).min_by(|&a, &b| (list[a] - v).abs().total_cmp(&(list[b] - v).abs())).unwrap()
}

fn delta_class(k: f64, y: i32) -> i8 {
    let delta = 8.0 * k * (y - HORIZON) as f64 / FX;
    let i = nearest(&EDGE_DELTAS, delta.abs()) as i8;
    if delta < 0.0 { -i } else { i }
}

impl Column<'_> {
    fn put(&mut self, row: i32, tile: (Key, u8)) {
        if (0..ROWS as i32).contains(&row) {
            self.frame.cells[row as usize * COLS + self.c] = tile;
        }
    }

    fn flat_key(&self, ceil: bool, height: i32, row: i32) -> Key {
        let r = if ceil { 9 - row } else { row - 10 };
        if r < 1 { return Key::Haze; }
        let h = (self.pose.eye - height).abs();
        let yc = r as f64 * 8.0 + 4.0;
        let z = h as f64 * FY / 64.0 / yc;
        if fog_at(z) >= 0.97 { return Key::Haze; }
        let theta = theta_rad(self.pose.theta);
        let quarter = ((self.pose.theta as i32 + 32) >> 6) as f64 * std::f64::consts::FRAC_PI_2;
        let phi = theta - quarter;
        let (qs, qc) = quarter.sin_cos();
        let (wx, wy) = (self.pose.x as f64 / 4.0 + z * 64.0 * self.dir.dx, self.pose.y as f64 / 4.0 + z * 64.0 * self.dir.dy);
        let (u, v) = (wx * qc + wy * qs, -wx * qs + wy * qc);
        let ph = |v: f64| (v.rem_euclid(32.0) / 2.0) as u8;
        let th = (((phi.to_degrees() + 45.0) / 90.0 * TH_CLASSES as f64) as usize).min(TH_CLASSES - 1) as u8;
        let tc = ((col_t(self.c) + 1.0) * 1.5) as u8;
        let hc = nearest(&HC_HEIGHTS.map(f64::ln), (h.max(1) as f64).ln()) as u8;
        Key::Flat { ceil, pat: 0, th, tc, row: r as u8, hc, u: ph(u), v: ph(v) }
    }

    fn wall_key(&self, mat: WallMat, s: i32, k: f64, u: i32, ld: i32, row: i32) -> Key {
        let z = FY / (64.0 * px_per_unit(s as f64));
        if fog_at(z) >= 0.97 { return Key::Haze; }
        let yc = row * 8 + 4 - HORIZON;
        let v = self.pose.eye as f64 - yc as f64 / px_per_unit(s as f64);
        let sl = nearest(&SLOPES, 8.0 * k * yc as f64 / FX) as u8;
        let ratio = 2f64.powf(-ld as f64 / 32.0);
        let rc = nearest(&RATIOS.map(f64::ln), ratio.ln()) as u8;
        let v = if mat.pat == STRIPES { 0 } else { v.rem_euclid(32.0) as u8 };
        let sl = if mat.pat == STRIPES { 4 } else { sl };
        Key::Wall { pat: mat.pat, sc: (s >> 4) as u8, rc, u: ((u & 127) * WALL_U as i32 / 128) as u8, v, sl }
    }

    fn tile(&mut self, surf: Surf, row: i32) -> (Key, u8) {
        let t = match surf {
            Surf::Floor(m, h) => (self.flat_key(false, h, row), m.pal),
            Surf::Ceil(m, h) => (self.flat_key(true, h, row), m.pal),
            Surf::Wall { mat, s, k, u, ld } => (self.wall_key(mat, s, k, u, ld, row), mat.pal),
            Surf::Haze => (Key::Haze, 0),
        };
        match t.0 {
            Key::Haze => self.frame.stats.haze += 1,
            Key::Wall { .. } => self.frame.stats.wall += 1,
            _ => self.frame.stats.flat += 1,
        }
        t
    }

    fn edge(&mut self, above: Surf, below: Surf, p: Pend, row: i32) -> (Key, u8) {
        self.frame.stats.edges += 1;
        if p.fog >= FOG_LEVELS { return (Key::Haze, 0); }
        use Surf::*;
        let y = (p.y - row * 8).clamp(-20, 28) as i8;
        let look = |s: Surf| match s {
            Floor(m, _) => (EDGE_FLOOR, m.pal),
            Ceil(m, _) => (EDGE_CEIL, m.pal),
            Wall { mat, .. } => (EDGE_WALL, mat.pal),
            Haze => (EDGE_FLOOR, 0),
        };
        let ((a, pa), (b, pb)) = (look(above), look(below));
        let own_above = y >= 4;
        (Key::Edge { above: a, below: b, own_above: own_above || pa == pb, own_below: !own_above || pa == pb, fog: p.fog, d: p.d, y },
         if own_above { pa } else { pb })
    }

    /// Draws `surf` upward from the open bottom to `y`, resolving the edge waiting there.
    fn fill_up(&mut self, surf: Surf, y: i32, d: i8, fog: u8) {
        if y >= self.bot_y { return; }
        let y = y.max(self.top_y);
        if let Some(p) = self.bot {
            let (lo, _) = edge_rows(p.y, p.d);
            while self.bot_row >= lo.max(self.top_row) {
                let t = self.edge(surf, p.surf, p, self.bot_row);
                self.put(self.bot_row, t);
                self.bot_row -= 1;
            }
        }
        let (_, hi) = edge_rows(y, d);
        while self.bot_row > hi && self.bot_row >= self.top_row {
            let t = self.tile(surf, self.bot_row);
            self.put(self.bot_row, t);
            self.bot_row -= 1;
        }
        self.bot_y = y;
        self.bot = Some(Pend { surf, y, d, fog });
    }

    fn fill_down(&mut self, surf: Surf, y: i32, d: i8, fog: u8) {
        if y <= self.top_y { return; }
        let y = y.min(self.bot_y);
        if let Some(p) = self.top {
            let (_, hi) = edge_rows(p.y, p.d);
            while self.top_row <= hi.min(self.bot_row) {
                let t = self.edge(p.surf, surf, p, self.top_row);
                self.put(self.top_row, t);
                self.top_row += 1;
            }
        }
        let (lo, _) = edge_rows(y, d);
        while self.top_row < lo && self.top_row <= self.bot_row {
            let t = self.tile(surf, self.top_row);
            self.put(self.top_row, t);
            self.top_row += 1;
        }
        self.top_y = y;
        self.top = Some(Pend { surf, y, d, fog });
    }

    fn finish(&mut self, surf: Surf) {
        if let Some(p) = self.top {
            let (_, hi) = edge_rows(p.y, p.d);
            while self.top_row <= hi.min(self.bot_row) {
                let t = self.edge(p.surf, surf, p, self.top_row);
                self.put(self.top_row, t);
                self.top_row += 1;
            }
        }
        if let Some(p) = self.bot {
            let (lo, _) = edge_rows(p.y, p.d);
            while self.bot_row >= lo.max(self.top_row) {
                let t = self.edge(surf, p.surf, p, self.bot_row);
                self.put(self.bot_row, t);
                self.bot_row -= 1;
            }
        }
        while self.top_row <= self.bot_row {
            let t = self.tile(surf, self.top_row);
            self.put(self.top_row, t);
            self.top_row += 1;
        }
    }

    /// Nothing solid within range: run the current floor and ceiling into the haze.
    fn fade_out(&mut self, map: &Map, cur: u8) {
        let a = *map.sector(cur);
        if a.floor < self.pose.eye { self.fill_up(Surf::Floor(a.floor_mat, a.floor), HORIZON + 1, 0, FOG_LEVELS); }
        if a.ceil > self.pose.eye { self.fill_down(Surf::Ceil(a.ceil_mat, a.ceil), HORIZON - 1, 0, FOG_LEVELS); }
        self.finish(Surf::Haze);
    }

    fn proj(&self, s: i32, height: i32) -> i32 {
        let rel = self.pose.eye - height;
        let y = exp_y(s + log_h(rel.abs()));
        if rel >= 0 { HORIZON + y } else { HORIZON - y }
    }

    /// Crossing from sector `cur` into `new`. Returns true when the column is finished.
    fn event(&mut self, map: &Map, cur: u8, new: u8, s: i32, k: f64, u: i32, ld: i32) -> bool {
        self.frame.stats.events += 1;
        let (a, b) = (*map.sector(cur), *map.sector(new));
        let z = FY / (64.0 * px_per_unit(s as f64));
        let fog = (fog_at(z) * FOG_LEVELS as f64).round() as u8;
        let yf = self.proj(s, a.floor);
        if a.floor < self.pose.eye { self.fill_up(Surf::Floor(a.floor_mat, a.floor), yf, delta_class(k, yf), fog); }
        let yc = self.proj(s, a.ceil);
        if a.ceil > self.pose.eye { self.fill_down(Surf::Ceil(a.ceil_mat, a.ceil), yc, delta_class(k, yc), fog); }
        let wall = |mat| Surf::Wall { mat, s, k, u, ld };
        if b.solid || z > 9.0 {
            self.finish(if z > 9.0 { Surf::Haze } else { wall(b.riser) });
            return true;
        }
        if b.floor > a.floor {
            let y = self.proj(s, b.floor);
            self.fill_up(wall(b.riser), y, delta_class(k, y), fog);
        }
        if b.ceil < a.ceil {
            let y = self.proj(s, b.ceil);
            self.fill_down(wall(b.riser), y, delta_class(k, y), fog);
        }
        self.top_y >= self.bot_y || self.top_row > self.bot_row
    }
}

/// Distance along an axis (8.8 cells) to a log scale value.
fn log_x(dist: i32) -> i32 {
    s_of_z(dist.max(1) as f64 / 256.0).round().min(230.0) as i32
}

pub fn render(map: &Map, pose: Pose) -> Frame {
    let mut frame = Frame { cells: vec![(Key::Haze, 0); COLS * ROWS], stats: Stats::default() };
    for c in 0..COLS {
        let dir = col_dir(pose.theta, c);
        let (sx, sy) = (if dir.dx >= 0.0 { 1 } else { -1 }, if dir.dy >= 0.0 { 1 } else { -1 });
        let toward = |p: i32, s: i32| if s > 0 { p & 255 } else { 255 - (p & 255) };
        let (fx, fy) = (toward(pose.x, sx), toward(pose.y, sy));
        let (fmaj, fmin) = if dir.x_major { (fx, fy) } else { (fy, fx) };
        let (mut cx, mut cy) = (pose.x >> 8, pose.y >> 8);
        let mut cur = map.at(cx, cy);
        let mut col = Column {
            c, dir, pose, frame: &mut frame,
            bot_y: ROWS as i32 * 8, bot_row: ROWS as i32 - 1, bot: None,
            top_y: 0, top_row: 0, top: None,
        };
        let d0 = 256 - fmaj;
        let mut acc = fmin + ((dir.m * d0) >> 8);
        let (mut n_maj, mut n_min) = (0, 0);
        // u grows to the right on screen on every face.
        let screen_u = |coord: i32, wx: f64| if wx >= 0.0 { coord } else { 255 - (coord & 255) };
        loop {
            col.frame.stats.steps += 1;
            if n_maj > 10 { col.fade_out(map, cur); break; }
            if acc >= 256 {
                acc -= 256;
                // Minor-axis face first: back up to where the ray crossed it.
                let back = if dir.m > 0 { (acc * 256 / dir.m).min(255) } else { 0 };
                let (s, k, ld, coord, wx);
                if dir.x_major {
                    cy += sy;
                    (s, k, ld) = (log_x(n_min * 256 + 256 - fmin) + dir.ldy, dir.ky, dir.ldy);
                    coord = if sx > 0 { 255 - back } else { back };
                    wx = -dir.dy;
                } else {
                    cx += sx;
                    (s, k, ld) = (log_x(n_min * 256 + 256 - fmin) + dir.ldx, dir.kx, dir.ldx);
                    coord = if sy > 0 { 255 - back } else { back };
                    wx = dir.dx;
                }
                n_min += 1;
                let new = map.at(cx, cy);
                if new != cur {
                    if col.event(map, cur, new, s, k, screen_u(coord, wx), ld) { break; }
                    cur = new;
                }
            }
            let (s, k, ld, coord, wx);
            if dir.x_major {
                cx += sx;
                (s, k, ld) = (log_x(n_maj * 256 + d0) + dir.ldx, dir.kx, dir.ldx);
                coord = if sy > 0 { acc } else { 255 - acc };
                wx = dir.dx;
            } else {
                cy += sy;
                (s, k, ld) = (log_x(n_maj * 256 + d0) + dir.ldy, dir.ky, dir.ldy);
                coord = if sx > 0 { acc } else { 255 - acc };
                wx = -dir.dy;
            }
            n_maj += 1;
            let new = map.at(cx, cy);
            if new != cur {
                if col.event(map, cur, new, s, k, screen_u(coord, wx), ld) { break; }
                cur = new;
            }
            acc += dir.m;
        }
    }
    frame
}
