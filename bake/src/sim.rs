//! Reference renderer: does on the PC what the console does, byte for byte.

use crate::{candy, decor, geom::*, map::*, paint, paint::*, sky, strips, strips::Strips, tables::*};

/// Surfaces no taller than this many pixels are left out.
pub const THIN: i32 = 3;
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub x: i32,
    pub y: i32,
    pub theta: u8,
    pub eye: i32,
}

/// What a screen tile shows, before anyone knows which tile that is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Look {
    Haze,
    /// `place`: height class * 32 + column; `at`: states of both line families, a << 4 | b
    Flat {
        ceil: bool,
        water: bool,
        angle: u8,
        row: u8,
        place: u8,
        at: u8,
    },
    /// Near the horizon: row and log height
    Plain {
        ceil: bool,
        water: bool,
        row: u8,
        lh: u8,
    },
    /// `tile`: haze grade << 4 | level
    Wall {
        tile: u8,
    },
    /// `y`: the line's height from the tile's top
    Edge {
        low: bool,
        set: u8,
        rise: u8,
        y: i8,
    },
    /// Candy stripes: how wide a pixel is, how hazy, and where in its pair of them
    Candy {
        width: u8,
        haze: u8,
        place: u8,
    },
    /// `x`: the sky's first pixel in the tile
    Sky {
        row: u8,
        x: u8,
    },
    /// From the wall tables: where its tile number and its bank are
    Strip {
        tile: u32,
        bank: u32,
        flip: bool,
    },
}

pub const NOSING: usize = 1;
pub const LINTEL: usize = 2;
pub const CEILING: usize = 3;
pub const BASE: usize = 4;
pub const MOLDING: usize = 5;
pub const DISTS: usize = 7;
/// Edges at least this distant only come with gentle rises, up to this many pixels a tile.
pub const FAR_DIST: usize = 3;
pub const GENTLE: usize = 7;

pub struct Frame {
    pub look: [Look; COLS * ROWS],
    pub pal: [u8; COLS * ROWS],
    pub drawn: [bool; COLS * ROWS],
    /// Log height of the floor or ceiling in a tile, 0 for everything else
    pub lh: [u8; COLS * ROWS],
    /// Scale of the wall that ends each column, 0 if it ends in haze or on something nearer
    pub ends: [u8; COLS],
    /// Walls that come from the tables, by column: scale and angle
    pub strip: [Option<(u8, u8)>; COLS],
    /// A picture shows that is made for another eye height.
    pub hung: bool,
}

/// A line across the column, with the rows its trim touches
#[derive(Clone, Copy)]
struct Edge {
    set: u8,
    y: i32,
    rise: u8,
    lo: i32,
    hi: i32,
    pal: u8,
}

/// The wall being drawn, as its column shows it
#[derive(Clone, Copy)]
struct Face {
    s: u8,
    kappa: usize,
    u: u8,
    /// Angle the view has to a wall along y, half a turn at most, if it would look like this one
    turn: Option<u8>,
    /// Which wall this is, unless its line is slanted
    plane: Option<Plane>,
}

/// Two columns with the same one of these, two apart, have the same wall between them.
#[derive(Clone, Copy, PartialEq)]
struct Plane {
    /// Log of its distance: the scale without the ray's direction
    log: u8,
    cur: u8,
    new: u8,
    /// Gridline across the ray's lesser axis
    minor: bool,
    oct: u8,
}

/// What neighboring columns of a wall share
#[derive(Clone, Copy)]
struct Run {
    plane: Plane,
    dist: usize,
    kappa: usize,
    grade: u8,
    /// Rises of its three lines, once one of the columns shows them
    rise: [Option<u8>; 3],
}
struct Column<'a> {
    t: &'a Tables,
    c: usize,
    th: &'a [u8],
    pose: Pose,
    frame: &'a mut Frame,
    bot_y: i32,
    bot_row: i32,
    bot: Option<Edge>,
    top_y: i32,
    top_row: i32,
    top: Option<Edge>,
    /// The wall two columns ago
    last: Option<Run>,
    /// Set while a wall with nothing in front of it is drawn
    run: Option<Run>,
    strips: Option<&'a Strips>,
    /// A floor or ceiling of another height was in the way.
    mixed: bool,
    /// The floor being drawn is water.
    wet: bool,
    /// There is sky instead of a ceiling.
    outside: bool,
}

/// S or another sum that must carry, since the second term is stored negative.
fn add_neg(a: u8, b: u8) -> Option<u8> {
    let s = a as u16 + b as u16;
    (s > 255).then_some(s as u8)
}

impl Column<'_> {
    fn put(&mut self, row: i32, look: Look, pal: u8) {
        let at = row as usize * COLS + self.c;
        self.frame.look[at] = look;
        self.frame.pal[at] = pal;
        self.frame.drawn[at] = true;
    }

    fn rise(&self, kappa: usize, y: i32) -> u8 {
        self.t.steps[kappa * STEP_ROWS + (y.clamp(0, 159) >> 2) as usize]
    }

    fn line(&mut self, kind: usize, y: i32, f: Face, pal: u8) -> Edge {
        let dist = self.run.map_or(self.t.edge_dist[f.s as usize] as usize, |r| r.dist);
        let (up, down) = paint::reach(kind, dist);
        let mut rise = self.rise(self.run.map_or(f.kappa, |r| r.kappa), y);
        if dist >= FAR_DIST {
            rise = rise.clamp((LEVEL - GENTLE) as u8, (LEVEL + GENTLE) as u8);
        }
        if let Some(run) = &mut self.run {
            rise = *run.rise[kind - BASE].get_or_insert(rise);
        }
        let row = |v: i32| self.t.row_of[v as usize] as i32;
        Edge {
            set: (kind * DISTS + dist) as u8,
            y,
            rise,
            lo: row(y + self.t.first_add[rise as usize] as i32 - up),
            hi: row(y + self.t.last_add[rise as usize] as i32 + down),
            pal,
        }
    }

    fn edge_row(&mut self, e: Edge, row: i32, above: u8, below: u8) {
        let y = e.y - row * 8;
        let look = Look::Edge { low: row >= ROWS as i32 / 2, set: e.set, rise: e.rise, y: y as i8 };
        self.put(row, look, if y >= 4 { above } else { below });
    }

    /// Rows of the lower open edge, now that what is above it is known
    fn resolve_bot(&mut self, pal: u8) {
        if let Some(e) = self.bot.take() {
            while self.bot_row >= e.lo.max(self.top_row) {
                self.edge_row(e, self.bot_row, pal, e.pal);
                self.bot_row -= 1;
            }
        }
    }

    fn resolve_top(&mut self, pal: u8) {
        if let Some(e) = self.top.take() {
            while self.top_row <= e.hi.min(self.bot_row) {
                self.edge_row(e, self.top_row, e.pal, pal);
                self.top_row += 1;
            }
        }
    }

    fn quarter(&self) -> usize {
        ((self.pose.theta as usize + 32) >> 6) & 3
    }

    fn flat(&mut self, ceil: bool, lh: u8, row: i32, pal: u8) {
        if ceil && self.outside {
            let x = sky::place(self.pose.theta, self.c);
            return self.put(row, Look::Sky { row: row as u8, x }, pal);
        }
        self.frame.lh[row as usize * COLS + self.c] = lh;
        let r = if ceil { 9 - row } else { row - 10 } as usize;
        // Only the usual height has tiles for it.
        let water = self.wet && !ceil && self.t.height_class[lh as usize] as usize == USUAL * 32;
        if r < PLAIN_ROWS {
            return self.put(row, Look::Plain { ceil, water, row: r as u8, lh }, pal);
        }
        let angle = ((self.pose.theta as usize + 32) & 63) * ANGLES / 64;
        let place = self.t.height_class[lh as usize] as usize + self.c;
        let spreads = self.t.spreads(angle, r, place);
        let (px, py) = (self.pose.x as u8, self.pose.y as u8);
        let (cu, cv) = match self.quarter() {
            0 => (px, py),
            1 => (py, !px),
            2 => (!px, !py),
            _ => (!py, px),
        };
        let oct = self.th[T_OCT + self.c];
        let back = oct & 128 != 0;
        let far = |axis: usize| {
            let log = lh as usize + self.th[axis + self.c] as usize;
            self.t.far[log + self.t.row_log[r]] as usize
        };
        let within = |at: u8| (at >> 1) as usize;
        let u = within(cu) + far(T_LU);
        let v = within(if back { !cv } else { cv }) + far(T_LV);
        let state = |spread: usize, mirrored: bool, at: usize| {
            self.t.states[(spread * 2 + mirrored as usize) * 256 + at]
        };
        let at = state(spreads[0], false, u) << 4 | state(spreads[1], back, v);
        self.put(
            row,
            Look::Flat { ceil, water, angle: angle as u8, row: r as u8, place: place as u8, at },
            pal,
        );
    }

    /// Floor from the open bottom up to a new edge at `y`, which starts to wait for what is above
    /// it
    fn fill_floor(&mut self, lh: u8, y: i32, pal: u8, kind: usize, f: Face) {
        self.resolve_bot(pal);
        let e = self.line(kind, y, f, pal);
        // from the horizon outward, as the console does
        let from = (e.hi + 1).max(self.top_row);
        for row in from..=self.bot_row {
            self.flat(false, lh, row, pal);
        }
        self.bot_row = self.bot_row.min(from - 1);
        self.bot_y = y;
        self.bot = Some(e);
    }

    fn fill_ceil(&mut self, lh: u8, y: i32, pal: u8, kind: usize, f: Face) {
        self.resolve_top(pal);
        let e = self.line(kind, y, f, pal);
        let from = (e.lo - 1).min(self.bot_row);
        for row in (self.top_row..=from).rev() {
            self.flat(true, lh, row, pal);
        }
        self.top_row = self.top_row.max(from + 1);
        self.top_y = y;
        self.top = Some(e);
    }

    fn grade(&self, f: Face) -> u8 {
        self.run.map_or(self.t.grade[(self.t.lean[f.kappa] | f.s >> 4) as usize], |r| r.grade)
    }

    /// What a wall shows where no pictures are
    fn step_look(&self, f: Face, b: &Sector) -> Look {
        if let (true, Some(turn)) = (b.candy(), f.turn) {
            return Look::Candy {
                width: candy::width_class(f.s, self.t.wide[turn as usize * COLS + self.c]) as u8,
                haze: candy::haze_class(f.s as usize),
                place: f.u % 128 / 2,
            };
        }
        Look::Wall { tile: self.grade(f) << 4 | self.t.level[f.s as usize] }
    }

    fn rows(&mut self, look: Look, from: i32, to: i32, pal: u8) {
        for row in from..=to {
            self.put(row, look, pal);
        }
    }

    fn lh(&self, rel: i32) -> u8 {
        if rel > 0 {
            self.t.log_t[rel as usize]
        } else {
            0
        }
    }

    /// Screen y of a height at scale `s`, whichever side of the eye it is on.
    fn project(&self, height: i32, s: u8) -> i32 {
        let rel = self.pose.eye - height;
        if rel > 0 {
            self.t.exp_floor[s as usize + self.lh(rel) as usize] as i32
        } else {
            self.t.exp_ceil[s as usize + self.lh(-rel) as usize] as i32
        }
    }

    /// Crossing from sector `cur` into `new`. Returns true when the column is finished.
    fn event(&mut self, map: &Map, cur: u8, new: u8, f: Face) -> bool {
        let (a, b) = (*map.sector(cur), *map.sector(new));
        self.wet = a.floor_mat.pat == WATER;
        self.outside = a.outside();
        let far = (f.s as usize) < S_FAR;
        let shut = b.shut() && !far;
        let last = shut || far;
        let thin = if last { 0 } else { THIN };
        let open = self.bot_y == 160 && self.top_y == 0 && (self.full(&a) || !self.roofed(&a));
        if let (true, true, Some(plane)) = (shut, open, f.plane) {
            let dist = self.t.edge_dist[f.s as usize] as usize;
            let same = self.last.filter(|r| r.plane == plane && r.dist == dist);
            let grade = self.grade(f);
            let fresh = Run { plane, dist, kappa: f.kappa, grade, rise: [None; 3] };
            self.run = Some(Run { kappa: f.kappa, ..same.unwrap_or(fresh) });
        }
        let tables = shut && !b.candy();
        if let (true, Some(turn), Some(strips)) = (tables && self.full(&a), f.turn, self.strips) {
            let found = strips.find(f.s, turn, self.c, f.u, b.riser.pat as usize);
            // Behind a pool or over a step, all of it may still be in view.
            let top = self.top.map_or(self.top_row, |e| e.hi + 1);
            let end = self.bot.map_or(self.bot_row + 1, |e| e.lo);
            if !self.mixed || found.span.0 as i32 >= top && found.span.1 as i32 <= end {
                self.frame.strip[self.c] = Some((f.s, turn));
                self.strip(strips, &a, &b, f, found);
                return true;
            }
        }
        self.mixed |= !last && !self.full(&b);
        let pal = |m: Mat| m.pal << 6;
        let riser = if far { 0 } else { pal(b.riser) };
        if last || (a.floor, a.floor_mat) != (b.floor, b.floor_mat) {
            let lh = self.lh(self.pose.eye - a.floor);
            let y = self.t.exp_floor[f.s as usize + lh as usize] as i32;
            if lh != 0 && y < self.bot_y - thin {
                let kind = if shut { BASE } else { 0 };
                self.fill_floor(lh, y, pal(a.floor_mat), kind, f);
            }
            if last {
                self.resolve_bot(riser);
            } else if b.floor > a.floor {
                let y = self.project(b.floor, f.s);
                if y < self.bot_y - THIN {
                    self.resolve_bot(riser);
                    if y <= self.top_y {
                        // It goes up past all that is still open.
                        self.resolve_top(riser);
                        self.side(f, &b, self.top_row, self.bot_row);
                        self.top_row = self.bot_row + 1;
                        return true;
                    }
                    let e = self.line(NOSING, y.min(159), f, riser);
                    let from = (e.hi + 1).max(self.top_row);
                    self.side(f, &b, from, self.bot_row);
                    self.bot_row = self.bot_row.min(from - 1);
                    self.bot_y = y;
                    self.bot = Some(e);
                }
            }
        }
        let near = f.s as f64 >= s_of_z(decor::PLAIN).round();
        if tables && near && self.pose.eye != a.eye() && self.top_row <= self.bot_row {
            self.frame.hung = true;
        }
        if tables && self.roofed(&a) && self.roofed_wall(&a, &b, f) {
            return true;
        }
        if far && a.outside() {
            // It goes down to the horizon, and no line ends it.
            self.resolve_top(pal(a.ceil_mat));
            for row in self.top_row..=self.bot_row.min(sky::TALL as i32 - 1) {
                self.flat(true, 0, row, pal(a.ceil_mat));
            }
            self.top_row = self.top_row.max(self.bot_row.min(sky::TALL as i32 - 1) + 1);
        } else if last
            || (a.ceil, a.ceil_mat) != (b.ceil, b.ceil_mat) && !(a.outside() && b.outside())
        {
            let lh = self.lh(a.ceil - self.pose.eye);
            let y = self.t.exp_ceil[f.s as usize + lh as usize] as i32;
            if lh != 0 && y > self.top_y + thin {
                let kind = if shut { MOLDING } else { CEILING };
                self.fill_ceil(lh, y, pal(a.ceil_mat), kind, f);
            }
            if last {
                self.resolve_top(riser);
            } else if b.ceil < a.ceil {
                let y = self.project(b.ceil, f.s).min(159);
                if y > self.top_y + THIN {
                    self.resolve_top(riser);
                    let e = self.line(LINTEL, y, f, riser);
                    let to = (e.lo - 1).min(self.bot_row);
                    self.side(f, &b, self.top_row, to);
                    self.top_row = self.top_row.max(to + 1);
                    self.top_y = y;
                    self.top = Some(e);
                }
            }
        }
        if last {
            if tables {
                self.frame.strip[self.c] = f.turn.map(|t| (f.s, t));
            }
            self.frame.ends[self.c] = if far { 0 } else { f.s };
            if far {
                self.rows(Look::Haze, self.top_row, self.bot_row, 0);
            } else if self.top_row <= self.bot_row {
                self.wall(f, &b);
            }
            return true;
        }
        if self.top_y >= self.bot_y {
            // Top and bottom met, so each is what the other's waiting edge was waiting for.
            if let (Some(top), Some(bot)) = (self.top, self.bot) {
                self.resolve_bot(top.pal);
                self.resolve_top(bot.pal);
            }
        }
        self.top_row > self.bot_row || self.top_y >= self.bot_y
    }

    /// Do the walls around this sector have their upper ends where the tables have them?
    fn roofed(&self, a: &Sector) -> bool {
        a.ceil - self.pose.eye == strips::TALL - strips::EYE && !a.outside()
    }

    /// The open rows show such a wall and the ceiling over it. False: a line that waits is in the
    /// way, or nothing is open.
    fn roofed_wall(&mut self, a: &Sector, b: &Sector, f: Face) -> bool {
        let (Some(turn), Some(strips), true) = (f.turn, self.strips, self.top_row <= self.bot_row)
        else {
            return false;
        };
        let found = strips.find(f.s, turn, self.c, f.u, b.riser.pat as usize);
        let pal = b.riser.pal << 6;
        let (top, end) = (found.span.0 as i32, found.span.1 as i32);
        let (mut from, mut to) = (top.max(self.top_row), end.min(self.bot_row + 1));
        if from >= to {
            from = if top > self.bot_row { self.bot_row + 1 } else { self.top_row };
            to = from;
        }
        if self.top.is_some_and(|e| e.hi >= from) {
            return false;
        }
        let beside = a.ceil_mat.pal << 6;
        self.resolve_top(beside);
        for row in self.top_row..from {
            self.flat(true, self.lh(a.ceil - self.pose.eye), row, beside);
        }
        for row in from..to {
            self.strip_row(
                strips,
                &found,
                row,
                if row < ROWS as i32 / 2 { beside } else { pal },
                b.tint(),
            );
        }
        self.rows(self.step_look(f, b), to, self.bot_row, pal);
        self.frame.strip[self.c] = Some((f.s, turn));
        self.frame.ends[self.c] = f.s;
        self.top_row = self.bot_row + 1;
        true
    }

    /// Do walls around this sector come from the tables?
    fn full(&self, a: &Sector) -> bool {
        self.roofed(a) && self.pose.eye == a.floor + strips::EYE
    }

    /// A wall from the tables, then the floor before it and the ceiling, with lines that still wait
    /// there
    fn strip(&mut self, strips: &Strips, a: &Sector, b: &Sector, f: Face, found: strips::Found) {
        self.frame.ends[self.c] = f.s;
        let (floor, ceil) = (a.floor_mat.pal << 6, a.ceil_mat.pal << 6);
        let (from, to) = (found.span.0 as i32, found.span.1 as i32);
        for row in from..to {
            self.strip_row(
                strips,
                &found,
                row,
                if row < ROWS as i32 / 2 { ceil } else { floor },
                b.tint(),
            );
        }
        let first = std::mem::replace(&mut self.top_row, to);
        self.resolve_bot(floor);
        for row in to..=self.bot_row {
            self.flat(false, self.lh(self.pose.eye - a.floor), row, floor);
        }
        (self.top_row, self.bot_row) = (first, from - 1);
        self.resolve_top(ceil);
        for row in (self.top_row..=self.bot_row).rev() {
            self.flat(true, self.lh(a.ceil - self.pose.eye), row, ceil);
        }
        self.top_row = self.bot_row + 1;
    }

    /// `beside`: palette of what shows more than the wall in some of its tiles
    fn strip_row(
        &mut self,
        strips: &Strips,
        found: &strips::Found,
        row: i32,
        beside: u8,
        tint: u8,
    ) {
        let (tile, bank) = found.row(row as usize);
        let pal = match (strips.data[bank] ^ strips::PALETTE_FLIP) >> 6 {
            strips::BESIDE => beside,
            own => (own ^ tint) << 6,
        };
        self.put(row, Look::Strip { tile: tile as u32, bank: bank as u32, flip: found.flip }, pal);
    }

    /// Rows of a step's side or a lintel's: a piece of the wall it is styled as, or one color
    fn side(&mut self, f: Face, b: &Sector, from: i32, to: i32) {
        if !b.styled {
            return self.rows(self.step_look(f, b), from, to, b.riser.pal << 6);
        }
        let open = (self.top_row, self.bot_row);
        (self.top_row, self.bot_row) = (from, to);
        if from <= to {
            self.wall(f, b);
        }
        (self.top_row, self.bot_row) = open;
    }

    /// The open rows between floor and ceiling show a wall. The tables hang from the eye, not from
    /// the floor: seen from another height, a wall just stands deeper or higher in them. Where they
    /// end, it is plain.
    fn wall(&mut self, f: Face, b: &Sector) {
        let pal = b.riser.pal << 6;
        self.rows(self.step_look(f, b), self.top_row, self.bot_row, pal);
        let near = f.s as f64 >= s_of_z(decor::PLAIN).round() && !b.candy();
        if let (true, Some(turn), Some(strips)) = (near, f.turn, self.strips) {
            let found = strips.find(f.s, turn, self.c, f.u, b.riser.pat as usize);
            let (from, to) = (found.span.0 as i32, found.span.1 as i32 - 1);
            for row in from.max(self.top_row)..=to.min(self.bot_row) {
                self.strip_row(strips, &found, row, pal, b.tint());
            }
        }
        self.top_row = self.bot_row + 1;
    }
}

/// Where a ray meets a cut cell's line
#[derive(Clone, Copy)]
struct Hit {
    /// Distance from the cell's near edge along the ray's main axis, 0 to 255
    along: i32,
    pace: u8,
    half: bool,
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
    (here, inside.then_some(Hit { along, pace: lie.pace, half: lie.half, falling, into: beyond }))
}

/// Without `strips`, their walls are drawn like all others.
pub fn render(t: &Tables, map: &Map, pose: Pose, strips: Option<&Strips>) -> Frame {
    let mut frame = Frame {
        look: [Look::Haze; COLS * ROWS],
        pal: [0; COLS * ROWS],
        drawn: [false; COLS * ROWS],
        lh: [0; COLS * ROWS],
        ends: [0; COLS],
        strip: [None; COLS],
        hung: false,
    };
    let mut done = [false; COLS];
    let mut last = None;
    for c in VIEW.rev().filter(|c| c % 2 == 0) {
        last = cast(t, map, pose, strips, &mut frame, c, last);
        done[c + 1] = match last {
            Some(Seen::Straight { run, again: true, lines, .. }) => {
                between(t, map, pose, strips, &mut frame, c + 1, run, lines);
                true
            }
            Some(Seen::Slanted { slope, halfway: Some((s, u)) }) => {
                let Slope { turn, cur, new, .. } = slope;
                let mut col = Column::new(t, pose, strips, &mut frame, map.sector(cur), c + 1);
                col.event(map, cur, new, Face { s, kappa: 0, u, plane: None, turn: Some(turn) });
                true
            }
            _ => false,
        };
    }
    for c in VIEW.filter(|c| c % 2 == 1 && !done[*c]) {
        cast(t, map, pose, strips, &mut frame, c, None);
    }
    frame
}

/// What a column that ends in a wall with nothing in front of it leaves for the next ones
#[derive(Clone, Copy)]
enum Seen {
    Straight {
        run: Run,
        /// The column before last showed the same wall.
        again: bool,
        /// Gridlines crossed on the way to it, on its axis
        lines: usize,
        /// The cell it was hit in, counted along it
        along: i32,
    },
    Slanted {
        slope: Slope,
        /// Scale and place halfway between the column before last and this one, if that showed the
        /// same
        halfway: Option<(u8, u8)>,
    },
}

/// A slanted wall with nothing in front of it
#[derive(Clone, Copy)]
struct Slope {
    turn: u8,
    cur: u8,
    new: u8,
    oct: u8,
    cell: (i32, i32),
    s: u8,
    u: u8,
}

/// Steps in scale that two columns of a slant may be apart, for the one between them to be halfway
const SMOOTH: i32 = 8;

impl Slope {
    fn halfway(self, last: Slope) -> Option<(u8, u8)> {
        let away = (self.cell.0 - last.cell.0).abs().max((self.cell.1 - last.cell.1).abs());
        let same =
            (self.turn, self.cur, self.new, self.oct) == (last.turn, last.cur, last.new, last.oct);
        let near = (self.s as i32 - last.s as i32).abs() <= SMOOTH;
        (same && near && away <= 1).then(|| {
            let s = (self.s as u32 + last.s as u32) / 2;
            (s as u8, self.u.wrapping_add(last.u.wrapping_sub(self.u) / 2))
        })
    }
}

impl<'a> Column<'a> {
    fn new(
        t: &'a Tables,
        pose: Pose,
        strips: Option<&'a Strips>,
        frame: &'a mut Frame,
        home: &Sector,
        c: usize,
    ) -> Column<'a> {
        let th = &t.theta[pose.theta as usize * 256..][..256];
        let mut new = Column {
            t,
            c,
            th,
            pose,
            frame,
            bot_y: 160,
            bot_row: ROWS as i32 - 1,
            bot: None,
            top_y: 0,
            top_row: 0,
            top: None,
            last: None,
            run: None,
            strips,
            mixed: false,
            wet: false,
            outside: false,
        };
        new.mixed = !new.full(home);
        new
    }
}

/// How far the camera is into its cell the way a column's ray goes: on the ray's main axis, then
/// the other one
fn inside(pose: Pose, oct: u8) -> (i32, i32) {
    let toward = |p: i32, neg: bool| if neg { 255 - (p & 255) } else { p & 255 };
    let (fx, fy) = (toward(pose.x, oct & 1 != 0), toward(pose.y, oct & 2 != 0));
    if oct & 4 != 0 {
        (fy, fx)
    } else {
        (fx, fy)
    }
}

/// `Face::turn` for a wall along y, or along x
fn turn(pose: Pose, along_x: bool) -> u8 {
    pose.theta.wrapping_add(along_x as u8 * 64) & 127
}

/// A column between two that show the same wall: no ray needed.
fn between(
    t: &Tables,
    map: &Map,
    pose: Pose,
    strips: Option<&Strips>,
    frame: &mut Frame,
    c: usize,
    run: Run,
    lines: usize,
) {
    let Plane { log, cur, new, minor, oct } = run.plane;
    let mut col = Column::new(t, pose, strips, frame, map.sector(cur), c);
    let (neg_x, neg_y, y_major) = (oct & 1 != 0, oct & 2 != 0, oct & 4 != 0);
    let la = col.th[if y_major == minor { T_LX } else { T_LY } + c];
    let m = col.th[T_M + c] as i32;
    let (fmaj, fmin) = inside(pose, oct);
    let u = if minor {
        let away = lines as i32 * 256 + 256 - fmin;
        !(fmaj + (away * (65536 / m.max(1)).min(65535) >> 8)) as u8
    } else {
        (fmin + (m * (255 - fmaj) >> 8) + m * lines as i32) as u8
    };
    let u = if (neg_x == neg_y) == y_major { !u } else { u };
    let kappa = run.kappa;
    col.run = Some(run);
    let turn = Some(turn(pose, y_major != minor));
    col.event(map, cur, new, Face { s: log.wrapping_add(la), kappa, u, plane: None, turn });
}

/// Sends a column's ray out and draws what it meets. `last`: the wall two columns ago
fn cast(
    t: &Tables,
    map: &Map,
    pose: Pose,
    strips: Option<&Strips>,
    frame: &mut Frame,
    c: usize,
    last: Option<Seen>,
) -> Option<Seen> {
    let scale = |n: usize, f: usize| if n < GRIDLINES { t.logs[n * 256 + f] } else { 0 };
    let th = &t.theta[pose.theta as usize * 256..][..256];
    let oct = th[T_OCT + c];
    let (neg_x, neg_y, y_major) = (oct & 1 != 0, oct & 2 != 0, oct & 4 != 0);
    let m = th[T_M + c] as i32;
    let (fmaj, fmin) = inside(pose, oct);
    let (mut cx, mut cy) = (pose.x >> 8, pose.y >> 8);
    let cur = map.sector_at(pose.x, pose.y);
    let mut col = Column::new(t, pose, strips, frame, map.sector(cur), c);
    col.last = match last {
        Some(Seen::Straight { run, .. }) => Some(run),
        _ => None,
    };
    // Screen-right orientation of u on x- and y-faces.
    let (flip_x, flip_y) = (neg_x, !neg_y);
    let mut acc = fmin + ((m * (255 - fmaj)) >> 8);
    let (mut n_maj, mut n_min) = (0usize, 0usize);
    let (maj_neg, min_neg) = if y_major { (neg_y, neg_x) } else { (neg_x, neg_y) };
    let mut window = if maj_neg { 23 } else { 0 } + if min_neg { 216 } else { 0 };
    // One face: x-face when `x_face`, at gridline n, u coordinate along the face.
    let cur_cell = std::cell::Cell::new(cur);
    let lines = std::cell::Cell::new(0);
    let along = std::cell::Cell::new(0);
    let slope = std::cell::Cell::new(None);
    // The slanted line of a cell, once the ray is known to meet it there
    let slant = |col: &mut Column, cut: &Cut, hit: Hit, n_maj: usize, cell: (i32, i32)| -> bool {
        let turned = pose.theta.wrapping_sub(cut.normal) as usize;
        let th2 = &t.theta[turned * 256..][..256];
        let back = fmaj - hit.along;
        let far = scale(n_maj - (back >= 0) as usize, (back & 255) as usize);
        let s = add_neg(far, th[if y_major { T_LY } else { T_LX } + c]).unwrap_or(0);
        let u = (hit.along * hit.pace as i32 >> 1) as u8 ^ (hit.half as u8) << 7;
        let flip = (neg_x == neg_y) == y_major;
        let u = if flip != hit.falling { !u } else { u };
        let (cur, new) = (cur_cell.get(), hit.into);
        let open = col.bot_y == 160 && col.top_y == 0 && strips.is_some();
        let pictures = map.sector(new).shut() && !map.sector(new).candy();
        if open && col.full(map.sector(cur)) && pictures && s as usize >= S_FAR {
            slope.set(Some(Slope { turn: turned as u8 & 127, cur, new, oct, cell, s, u }));
        }
        let face = Face {
            s,
            kappa: th2[T_KX + c] as usize,
            u,
            plane: None,
            turn: Some(turned as u8 & 127),
        };
        let done = col.event(map, cur, new, face);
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
            return inside.is_some_and(|(cut, hit)| slant(col, cut, hit, n_maj, (cx, cy)));
        }
        let (l, k, flip) = if x_face { (T_LX, T_KX, flip_x) } else { (T_LY, T_KY, flip_y) };
        let s = add_neg(scale(n, f as usize), th[l + c]).unwrap_or(0);
        let u = if flip { !(coord as u8) } else { coord as u8 };
        let minor = x_face == y_major;
        let plane = Plane { log: s.wrapping_sub(th[l + c]), cur, new, minor, oct };
        let face = Face {
            s,
            kappa: th[k + c] as usize,
            u,
            plane: Some(plane),
            turn: Some(turn(pose, !x_face)),
        };
        lines.set(n);
        along.set(if x_face { cy } else { cx });
        let done = col.event(map, cur, new, face);
        cur_cell.set(new);
        done || inside.is_some_and(|(cut, hit)| slant(col, cut, hit, n_maj, (cx, cy)))
    };
    'ray: {
        let home = map.at(cx, cy);
        if home >= CUT {
            let cut = &map.cuts[(home - CUT) as usize];
            let (_, hit) = meet(&cut.lie(oct & 7), acc - m, m, fmaj + 1);
            if hit.is_some_and(|hit| slant(&mut col, cut, hit, 0, (cx, cy))) {
                break 'ray;
            }
        }
        loop {
            if acc >= 256 {
                acc -= 256;
                window += if min_neg { -24 } else { 24 };
                if !(0..256).contains(&window) {
                    let k = th[if y_major { T_KX } else { T_KY } + c] as usize;
                    col.event(
                        map,
                        cur_cell.get(),
                        0,
                        Face { s: 0, kappa: k, u: 0, plane: None, turn: None },
                    );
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
    if let Some(slope) = slope.get() {
        let halfway = match last {
            Some(Seen::Slanted { slope: last, .. }) => slope.halfway(last),
            _ => None,
        };
        return Some(Seen::Slanted { slope, halfway });
    }
    let (run, along) = (col.run?, along.get());
    // Any further apart, and there could be a gap in the wall between them.
    let again = matches!(last, Some(Seen::Straight { run: r, along: a, .. })
        if r.plane == run.plane && (a - along).abs() <= 1);
    Some(Seen::Straight { run, again, lines: lines.get(), along })
}
