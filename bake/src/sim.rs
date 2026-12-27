//! Reference renderer: does on the PC what the console does, byte for byte.

use crate::{geom::*, map::*, paint, paint::*, strips, tables::*};

/// Surfaces no taller than this many pixels are left out.
pub const THIN: i32 = 3;
/// Lintels at least this tall get a border of hearts, like walls: doors.
pub const TALL: i32 = 40;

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
    Flat { ceil: bool, angle: u8, row: u8, place: u8, at: u8 },
    /// Near the horizon: row and log height
    Plain { ceil: bool, row: u8, lh: u8 },
    /// `tile`: haze level << 4 | state
    Wall { bank: u8, tile: u8 },
    /// `y`: the line's height from the tile's top
    Edge { low: bool, set: u8, rise: u8, y: i8 },
    /// `bank` and `tile`: the wall that shows where nothing of the heart does
    Heart { set: u8, dx: u8, y: i8, bank: u8, tile: u8 },
}

/// Banks of wall tiles, times the haze grades
pub const W_BOARDS: u8 = 0;
pub const W_STRIPES: u8 = 5;
pub const W_NARROW: u8 = 10;
pub const W_SEAMS: u8 = 15;
pub const WALL_BANKS: usize = 20;
/// The state of a stripes tile that is all one color
pub const ALL_MID: u8 = 8;

pub const NOSING: usize = 1;
pub const LINTEL: usize = 2;
pub const CEILING: usize = 3;
pub const BASE_PLAIN: usize = 4;
pub const BASE_BOARDS: usize = 5;
pub const MOLDING_PLAIN: usize = 10;
pub const MOLDING_STRIPES: usize = 11;
pub const RAIL_BOARDS: usize = 21;
pub const RAIL_STRIPES: usize = 26;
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
    /// Columns whose wall comes from the tables: its scale, and whether it runs along x
    pub strip: [Option<(u8, bool)>; COLS],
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
    /// log of the ray's direction across the face
    la: u8,
    u: u8,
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
const BASE: usize = 0;
const MOLDING: usize = 1;
const RAIL_LINE: usize = 2;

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

    fn line(&mut self, combo: usize, y: i32, f: Face, pal: u8) -> Edge {
        let dist = self.run.map_or(self.t.edge_dist[f.s as usize] as usize, |r| r.dist);
        let (up, down) = paint::reach(combo, dist);
        let mut rise = self.rise(self.run.map_or(f.kappa, |r| r.kappa), y);
        if dist >= FAR_DIST {
            rise = rise.clamp((LEVEL - GENTLE) as u8, (LEVEL + GENTLE) as u8);
        }
        if let Some(run) = &mut self.run {
            let kind = match combo {
                RAIL_BOARDS.. => RAIL_LINE,
                MOLDING_PLAIN.. => MOLDING,
                _ => BASE,
            };
            rise = *run.rise[kind].get_or_insert(rise);
        }
        let row = |v: i32| self.t.row_of[v as usize] as i32;
        Edge {
            set: (combo * DISTS + dist) as u8,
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
        self.frame.lh[row as usize * COLS + self.c] = lh;
        let r = if ceil { 9 - row } else { row - 10 } as usize;
        if r < PLAIN_ROWS {
            return self.put(row, Look::Plain { ceil, row: r as u8, lh }, pal);
        }
        let angle = ((self.pose.theta as usize + 32) & 63) * ANGLES / 64;
        let place = self.t.height_class[ceil as usize][lh as usize] as usize + self.c;
        let spreads = self.t.spreads(ceil, angle, r, place);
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
            self.t.far[ceil as usize][log + self.t.row_log[r]] as usize
        };
        let within = |at: u8| (at >> ceil as u8 & 127) as usize;
        let u = within(cu) + far(T_LU);
        let v = within(if back { !cv } else { cv }) + far(T_LV);
        let state = |spread: usize, mirrored: bool, at: usize| {
            self.t.states[((ceil as usize * SPREADS + spread) * 2 + mirrored as usize) * 256 + at]
        };
        let a = state(spreads[0], false, u) << 4;
        // A lamp needs both: without one state the other doesn't matter.
        let at = if ceil && a == 0 { 0 } else { a | state(spreads[1], back, v) };
        self.put(row, Look::Flat { ceil, angle: angle as u8, row: r as u8, place: place as u8, at }, pal);
    }

    /// Floor from the open bottom up to a new edge at `y`, which starts to wait for what is above it
    fn fill_floor(&mut self, lh: u8, y: i32, pal: u8, combo: usize, f: Face) {
        self.resolve_bot(pal);
        let e = self.line(combo, y, f, pal);
        // from the horizon outward, as the console does
        let from = (e.hi + 1).max(self.top_row);
        for row in from..=self.bot_row {
            self.flat(false, lh, row, pal);
        }
        self.bot_row = self.bot_row.min(from - 1);
        self.bot_y = y;
        self.bot = Some(e);
    }

    fn fill_ceil(&mut self, lh: u8, y: i32, pal: u8, combo: usize, f: Face) {
        self.resolve_top(pal);
        let e = self.line(combo, y, f, pal);
        let from = (e.lo - 1).min(self.bot_row);
        for row in (self.top_row..=from).rev() {
            self.flat(true, lh, row, pal);
        }
        self.top_row = self.top_row.max(from + 1);
        self.top_y = y;
        self.top = Some(e);
    }

    /// Haze level and grade of a face
    fn haze(&self, f: Face) -> (u8, u8) {
        let lean = self.t.lean[f.kappa];
        let grade = self.t.grade[(lean | f.s >> 4) as usize];
        (self.t.level[f.s as usize] << 4, self.run.map_or(grade, |r| r.grade))
    }

    fn step_look(&self, f: Face) -> Look {
        let (level, grade) = self.haze(f);
        Look::Wall { bank: W_STRIPES + grade, tile: level | ALL_MID }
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

    /// The wall over its rail, or a door
    fn seams_look(&self, f: Face) -> Look {
        let (level, grade) = self.haze(f);
        let side = add_neg(f.s, f.la).unwrap_or(0) as usize >> 2;
        let state = self.t.boards[side * 64 + (f.u & 63) as usize] & 15;
        Look::Wall { bank: W_SEAMS + grade, tile: level | state }
    }

    /// A row of hearts whose middles are `height` high, over rows `from` to `to`
    fn border(&mut self, height: i32, f: Face, from: i32, to: i32, pal: u8) {
        let Look::Wall { bank, tile } = self.seams_look(f) else { return };
        let size = self.t.heart_size[f.s as usize];
        if size == NO_BORDER {
            return;
        }
        let side = add_neg(f.s, f.la).unwrap_or(0) as usize >> 2;
        let dx = self.t.hearts[side * 128 + (f.u & 127) as usize];
        if dx == NO_HEART {
            return;
        }
        let y = self.project(height, f.s);
        let shift = self.t.heart_shift[self.rise(f.kappa, y) as usize * 64 + dx as usize] as i8 as i32;
        let y = y + shift;
        // Squeezed hearts for walls seen at a flat angle
        let set = size * 2 + (f.la < SQUEEZED) as u8;
        let r = HEART_ROWS[size as usize];
        if !(8..77).contains(&y) {
            return;
        }
        // Only the tiles above the horizon include hearts.
        let to = to.min(ROWS as i32 / 2 - 1);
        for row in ((y - r).max(0) >> 3).max(from)..=((y + r) >> 3).min(to) {
            self.put(row, Look::Heart { set, dx, y: (y - row * 8) as i8, bank, tile }, pal);
        }
    }

    /// Crossing from sector `cur` into `new`. Returns true when the column is finished.
    fn event(&mut self, map: &Map, cur: u8, new: u8, f: Face) -> bool {
        let (a, b) = (*map.sector(cur), *map.sector(new));
        let far = (f.s as usize) < S_FAR;
        let last = b.solid || far;
        let thin = if last { 0 } else { THIN };
        if let (true, 160, 0, Some(plane)) = (b.solid && !far, self.bot_y, self.top_y, f.plane) {
            let dist = self.t.edge_dist[f.s as usize] as usize;
            let same = self.last.filter(|r| r.plane == plane && r.dist == dist);
            let grade = self.haze(f).1;
            let fresh = Run { plane, dist, kappa: f.kappa, grade, rise: [None; 3] };
            self.run = Some(Run { kappa: f.kappa, ..same.unwrap_or(fresh) });
        }
        if let (true, 160, 0, Some(plane)) = (b.solid && !far, self.bot_y, self.top_y, f.plane.or(self.run.map(|r| r.plane))) {
            if a.ceil - a.floor == strips::TALL && self.pose.eye == a.floor + strips::EYE {
                self.frame.strip[self.c] = Some((f.s, (plane.oct & 4 != 0) != plane.minor));
            }
        }
        let pal = |m: Mat| m.pal << 6;
        let riser = if far { 0 } else { pal(b.riser) };
        let boards = b.riser.pat == 0;
        let side = add_neg(f.s, f.la).unwrap_or(0) as usize >> 2;
        if last || (a.floor, a.floor_mat) != (b.floor, b.floor_mat) {
            let lh = self.lh(self.pose.eye - a.floor);
            let y = self.t.exp_floor[f.s as usize + lh as usize] as i32;
            if lh != 0 && y < self.bot_y - thin {
                let combo = match (b.solid && !far, boards) {
                    (true, true) => {
                        BASE_BOARDS + (self.t.boards[side * 64 + (f.u & 63) as usize] >> 4) as usize
                    }
                    (true, false) => BASE_PLAIN,
                    _ => 0,
                };
                self.fill_floor(lh, y, pal(a.floor_mat), combo, f);
            }
            if last {
                self.resolve_bot(riser);
            } else if b.floor > a.floor {
                let y = self.project(b.floor, f.s);
                if y < self.bot_y - THIN {
                    self.resolve_bot(riser);
                    let e = self.line(NOSING, y.min(159), f, riser);
                    let from = (e.hi + 1).max(self.top_row);
                    self.rows(self.step_look(f), from, self.bot_row, riser);
                    self.bot_row = self.bot_row.min(from - 1);
                    self.bot_y = y;
                    self.bot = Some(e);
                }
            }
        }
        if last || (a.ceil, a.ceil_mat) != (b.ceil, b.ceil_mat) {
            let lh = self.lh(a.ceil - self.pose.eye);
            let y = self.t.exp_ceil[f.s as usize + lh as usize] as i32;
            if lh != 0 && y > self.top_y + thin {
                let combo = match (b.solid && !far, boards) {
                    (true, true) => MOLDING_PLAIN,
                    (true, false) => {
                        MOLDING_STRIPES
                            + self.t.stripe_edges[side * 128 + (f.u & 127) as usize] as usize
                    }
                    _ => CEILING,
                };
                self.fill_ceil(lh, y, pal(a.ceil_mat), combo, f);
            }
            if last {
                self.resolve_top(riser);
            } else if b.ceil < a.ceil {
                let y = self.project(b.ceil, f.s).min(159);
                if y > self.top_y + THIN {
                    self.resolve_top(riser);
                    let e = self.line(LINTEL, y, f, riser);
                    let to = (e.lo - 1).min(self.bot_row);
                    let door = boards && a.ceil - b.ceil >= TALL;
                    let look = if door { self.seams_look(f) } else { self.step_look(f) };
                    self.rows(look, self.top_row, to, riser);
                    if door {
                        self.border(a.ceil - BORDER, f, self.top_row, to, riser);
                    }
                    self.top_row = self.top_row.max(to + 1);
                    self.top_y = y;
                    self.top = Some(e);
                }
            }
        }
        if last {
            self.frame.ends[self.c] = if far { 0 } else { f.s };
            if far {
                self.rows(Look::Haze, self.top_row, self.bot_row, 0);
            } else if self.top_row <= self.bot_row {
                self.wall(&a, boards, f, side, riser);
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

    /// The open rows between floor and ceiling show a wall: two bands with a rail between them.
    fn wall(&mut self, a: &Sector, boards: bool, f: Face, side: usize, pal: u8) {
        let (level, grade) = self.haze(f);
        let mid = Look::Wall { bank: W_STRIPES + grade, tile: level | ALL_MID };
        let (upper, lower, combo) = if boards {
            let b = self.t.boards[side * 64 + (f.u & 63) as usize];
            let low = Look::Wall { bank: W_BOARDS + grade, tile: level | b & 15 };
            (self.seams_look(f), low, RAIL_BOARDS + (b >> 4) as usize)
        } else {
            let at = side * 128 + (f.u & 127) as usize;
            let n = self.t.stripes[at];
            let bank = if n & 16 != 0 { W_NARROW } else { W_STRIPES } + grade;
            let up = Look::Wall { bank, tile: level | n & 15 };
            (up, mid, RAIL_STRIPES + self.t.stripe_edges[at] as usize)
        };
        let y = self.project(a.floor + RAIL, f.s);
        let (top, bot) = (self.top_row, self.bot_row);
        let mut open = bot;
        if y < 160 {
            let e = self.line(combo, y, f, pal);
            self.rows(lower, (e.hi + 1).max(top), bot, pal);
            for row in e.lo.max(top)..=e.hi.min(bot) {
                self.edge_row(e, row, pal, pal);
            }
            open = open.min(e.lo - 1);
        }
        self.rows(upper, top, open, pal);
        if boards {
            self.border(a.ceil - BORDER, f, top, open, pal);
        }
        self.top_row = bot + 1;
    }
}

/// Half a heart's height by size, in pixels
pub const HEART_ROWS: [i32; 8] = [3, 4, 5, 6, 7, 9, 11, 13];
/// Faces with a log direction below this are seen at a flat angle.
pub const SQUEEZED: u8 = 220;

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

pub fn render(t: &Tables, map: &Map, pose: Pose) -> Frame {
    let mut frame = Frame {
        look: [Look::Haze; COLS * ROWS],
        pal: [0; COLS * ROWS],
        drawn: [false; COLS * ROWS],
        lh: [0; COLS * ROWS],
        ends: [0; COLS],
        strip: [None; COLS],
    };
    let mut done = [false; COLS];
    let mut last = None;
    for c in VIEW.rev().filter(|c| c % 2 == 0) {
        last = cast(t, map, pose, &mut frame, c, last);
        if let Some(seen) = last.filter(|s| s.again) {
            between(t, map, pose, &mut frame, c + 1, seen);
            done[c + 1] = true;
        }
    }
    for c in VIEW.filter(|c| c % 2 == 1 && !done[*c]) {
        cast(t, map, pose, &mut frame, c, None);
    }
    frame
}

/// What a column that ends in a wall with nothing in front of it leaves for the next ones
#[derive(Clone, Copy)]
struct Seen {
    run: Run,
    /// The column before last showed the same wall.
    again: bool,
    /// Gridlines crossed on the way to it, on its axis
    lines: usize,
    /// The cell it was hit in, counted along it
    along: i32,
}

impl<'a> Column<'a> {
    fn new(t: &'a Tables, pose: Pose, frame: &'a mut Frame, c: usize) -> Column<'a> {
        let th = &t.theta[pose.theta as usize * 256..][..256];
        Column {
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
        }
    }
}

/// How far the camera is into its cell the way a column's ray goes: on the ray's main axis, then the
/// other one
fn inside(pose: Pose, oct: u8) -> (i32, i32) {
    let toward = |p: i32, neg: bool| if neg { 255 - (p & 255) } else { p & 255 };
    let (fx, fy) = (toward(pose.x, oct & 1 != 0), toward(pose.y, oct & 2 != 0));
    if oct & 4 != 0 {
        (fy, fx)
    } else {
        (fx, fy)
    }
}

/// A column between two that show the same wall: no ray needed.
fn between(t: &Tables, map: &Map, pose: Pose, frame: &mut Frame, c: usize, seen: Seen) {
    let mut col = Column::new(t, pose, frame, c);
    let Plane { log, cur, new, minor, oct } = seen.run.plane;
    let (neg_x, neg_y, y_major) = (oct & 1 != 0, oct & 2 != 0, oct & 4 != 0);
    let la = col.th[if y_major == minor { T_LX } else { T_LY } + c];
    let m = col.th[T_M + c] as i32;
    let (fmaj, fmin) = inside(pose, oct);
    let u = if minor {
        let away = seen.lines as i32 * 256 + 256 - fmin;
        !(fmaj + (away * (65536 / m.max(1)).min(65535) >> 8)) as u8
    } else {
        (fmin + (m * (255 - fmaj) >> 8) + m * seen.lines as i32) as u8
    };
    let u = if (neg_x == neg_y) == y_major { !u } else { u };
    let kappa = seen.run.kappa;
    col.run = Some(seen.run);
    col.event(map, cur, new, Face { s: log.wrapping_add(la), kappa, la, u, plane: None });
}

/// Sends a column's ray out and draws what it meets. `last`: the wall two columns ago
fn cast(
    t: &Tables,
    map: &Map,
    pose: Pose,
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
    let mut col = Column::new(t, pose, frame, c);
    col.last = last.map(|l| l.run);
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
    // The slanted line of a cell, once the ray is known to meet it there
    let slant = |col: &mut Column, cut: &Cut, hit: Hit, n_maj: usize| -> bool {
        let turned = pose.theta.wrapping_sub(cut.normal) as usize;
        let th2 = &t.theta[turned * 256..][..256];
        let back = fmaj - hit.along;
        let far = scale(n_maj - (back >= 0) as usize, (back & 255) as usize);
        let s = add_neg(far, th[if y_major { T_LY } else { T_LX } + c]).unwrap_or(0);
        let u = (hit.along * hit.pace as i32 >> 1) as u8;
        let flip = (neg_x == neg_y) == y_major;
        let u = if flip != hit.falling { !u } else { u };
        let new = hit.into;
        let face = Face { s, kappa: th2[T_KX + c] as usize, la: th2[T_LX + c], u, plane: None };
        let done = col.event(map, cur_cell.get(), new, face);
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
        let u = if flip { !(coord as u8) } else { coord as u8 };
        let minor = x_face == y_major;
        let plane = Plane { log: s.wrapping_sub(th[l + c]), cur, new, minor, oct };
        let face = Face { s, kappa: th[k + c] as usize, la: th[l + c], u, plane: Some(plane) };
        lines.set(n);
        along.set(if x_face { cy } else { cx });
        let done = col.event(map, cur, new, face);
        cur_cell.set(new);
        done || inside.is_some_and(|(cut, hit)| slant(col, cut, hit, n_maj))
    };
    let home = map.at(cx, cy);
    if home >= CUT {
        let cut = &map.cuts[(home - CUT) as usize];
        let (_, hit) = meet(&cut.lie(oct & 7), acc - m, m, fmaj + 1);
        if hit.is_some_and(|hit| slant(&mut col, cut, hit, 0)) {
            return None;
        }
    }
    loop {
        if acc >= 256 {
            acc -= 256;
            window += if min_neg { -24 } else { 24 };
            if !(0..256).contains(&window) {
                let k = th[if y_major { T_KX } else { T_KY } + c] as usize;
                col.event(map, cur_cell.get(), 0, Face { s: 0, kappa: k, la: 0, u: 0, plane: None });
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
    let run = col.run?;
    let along = along.get();
    // Any further apart, and there could be a gap in the wall between them.
    let again = last.is_some_and(|l| l.run.plane == run.plane && (l.along - along).abs() <= 1);
    Some(Seen { run, again, lines: lines.get(), along })
}
