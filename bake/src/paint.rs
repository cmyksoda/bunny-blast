//! Paints ideal 8x8 tiles in the four color roles: 0 haze, 1 white, 2 mid, 3 dark.
//! Everything is made of straight lines and flat areas, so a few numbers describe a tile exactly.

use crate::geom::*;

pub type Tile = [u8; 64];
type Mix = [f64; 4];

/// Rise of an edge across one tile, in pixels. Edges come as 0..=34: falling, level (17), rising.
pub const RISES: [f64; 18] = [
    0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.5, 11.0, 13.0, 15.0, 17.5, 20.5, 24.0, 28.0, 34.0,
];
pub const LEVEL: usize = 17;

/// Cells away where the haze begins, and where nothing else is left
pub const HAZE: (f64, f64) = (2.6, 11.0);

/// Distance classes of edges, by their middle and by where the next one begins, in cells: they set the
/// haze and how thick lines are.
pub const EDGE_Z: [f64; 7] = [0.8, 1.45, 2.25, 2.95, 3.65, 4.35, 5.05];
pub const EDGE_BEGINS: [f64; 6] = [1.0, 1.9, 2.6, 3.3, 4.0, 4.7];

const BAYER: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// How much haze covers something `z` cells away.
pub fn fog_at(z: f64) -> f64 {
    ((z - HAZE.0) / (HAZE.1 - HAZE.0)).clamp(0.0, 1.0)
}

fn solid(i: usize) -> Mix {
    let mut m = [0.0; 4];
    m[i] = 1.0;
    m
}

fn half(a: usize, b: usize) -> Mix {
    let mut m = [0.0; 4];
    m[a] += 0.5;
    m[b] += 0.5;
    m
}

fn centered(v: f64, p: f64) -> f64 {
    (v + p / 2.0).rem_euclid(p) - p / 2.0
}

/// Resolves a supersampled mix plus haze into one color role.
fn pick(mix: Mix, fog: f64, x: usize, y: usize) -> u8 {
    if (BAYER[y & 7][x & 7] as f64 + 0.5) / 64.0 < fog {
        return 0;
    }
    // Sharpening keeps shapes crisp and leaves dither for true halftones.
    let w = mix.map(|m| m * m * m);
    let total: f64 = w.iter().sum();
    let th = (BAYER[(y + 1) & 7][(x + 2) & 7] as f64 + 0.5) / 64.0 * total;
    let mut acc = 0.0;
    for i in [3, 2, 0, 1] {
        acc += w[i];
        if th < acc {
            return i as u8;
        }
    }
    1
}

/// Samples are taken with 0, 0 in the tile's middle; `fog` gets pixel centers.
fn paint(fog: impl Fn(f64, f64) -> f64, sample: impl Fn(f64, f64) -> Mix) -> Tile {
    const N: usize = 4;
    let mut out = [0u8; 64];
    for y in 0..8 {
        for x in 0..8 {
            let mut mix = [0.0; 4];
            for j in 0..N {
                for i in 0..N {
                    let sx = x as f64 + (i as f64 + 0.5) / N as f64 - 4.0;
                    let sy = y as f64 + (j as f64 + 0.5) / N as f64 - 4.0;
                    let m = sample(sx, sy);
                    for k in 0..4 {
                        mix[k] += m[k] / (N * N) as f64;
                    }
                }
            }
            out[y * 8 + x] = pick(mix, fog(x as f64 - 3.5, y as f64 - 3.5), x, y);
        }
    }
    out
}

// ---------------------------------------------------------------- walls

/// What shows beside each other in a wall's tile. x counts from the tile's left edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Band {
    Mid,
    White,
    /// White boards: a dark gap at each of these places, this wide
    Boards { at: f64, every: f64, gap: f64 },
    /// A white stripe begins at `at`; it and the gap after it are `wide`
    Stripes { at: f64, wide: f64 },
    /// Mid, with a stitched white seam this wide
    Seam { at: f64, wide: f64 },
    Halftone,
}

/// Stitches along a seam, the same in every tile so that they go on down the wall
fn stitch(y: f64) -> bool {
    (1.0..6.0).contains(&y)
}

impl Band {
    fn at(self, x: f64, y: f64) -> Mix {
        match self {
            Band::Mid => solid(2),
            Band::White => solid(1),
            Band::Boards { at, every, gap } => {
                if (x - at).rem_euclid(every) < gap {
                    solid(3)
                } else {
                    solid(1)
                }
            }
            Band::Stripes { at, wide } => {
                if (x - at).rem_euclid(wide * 2.0) < wide {
                    solid(1)
                } else {
                    solid(2)
                }
            }
            Band::Seam { at, wide } => {
                if (at..at + wide).contains(&x) && stitch(y) {
                    solid(1)
                } else {
                    solid(2)
                }
            }
            Band::Halftone => half(1, 2),
        }
    }

    pub fn is_white(self, x: f64) -> bool {
        self.at(x, 0.0)[1] == 1.0
    }
}

const FAR: f64 = 1000.0;
/// States of a boards tile, 16: none, a gap at 0..=7, a wide one cut off on the left, then narrow boards.
pub fn boards(state: usize, near: bool) -> Band {
    let gap = if near { 2.0 } else { 1.0 };
    match state {
        1..=8 => Band::Boards { at: state as f64 - 1.0, every: FAR, gap },
        9 if near => Band::Boards { at: -1.0, every: FAR, gap },
        10..=12 => Band::Boards { at: (state - 10) as f64 * 2.0, every: 6.0, gap: 1.0 },
        13 | 14 => Band::Boards { at: (state - 13) as f64 * 2.0, every: 4.0, gap: 1.0 },
        15 => Band::Boards { at: 0.0, every: 3.0, gap: 0.6 },
        _ => Band::White,
    }
}

/// The same wall over its rail: seams go up from the boards' gaps, until those are too narrow.
pub fn seams(state: usize, near: bool) -> Band {
    match boards(state, near) {
        Band::Boards { at, every: FAR, gap } => Band::Seam { at, wide: gap },
        _ => Band::Mid,
    }
}

/// States of a stripes tile: 0..=15 one border at 0..=7 with white right of it, or left of it;
/// 16..=31 several narrow stripes. 8 is all mid.
pub fn stripes(state: usize) -> Band {
    match state {
        0 => Band::White,
        8 => Band::Mid,
        1..=7 => Band::Stripes { at: state as f64, wide: FAR },
        9..=15 => Band::Stripes { at: state as f64 - 8.0 - FAR, wide: FAR },
        16..=21 => Band::Stripes { at: (state - 16) as f64 * 2.0, wide: 6.0 },
        22..=25 => Band::Stripes { at: (state - 22) as f64 * 2.0, wide: 4.0 },
        26..=28 => Band::Stripes { at: (state - 26) as f64 * 2.0, wide: 3.0 },
        _ => Band::Halftone,
    }
}

/// Haze levels of wall tiles: 0 is close enough for thick lines, 1 clear, then ever hazier.
pub const LEVELS: usize = 16;
/// Change of the haze across a tile
pub const GRADES: [f64; 5] = [-0.16, -0.06, 0.0, 0.06, 0.16];

pub fn level_fog(level: usize) -> f64 {
    (level.max(1) - 1) as f64 / 15.0
}

pub fn wall(band: Band, level: usize, grade: usize) -> Tile {
    let fog = level_fog(level);
    // Clear walls stay clear: no specks where the haze only just begins.
    let grade = if level < 2 { 0.0 } else { GRADES[grade] };
    paint(|x, _| (fog + grade * x / 8.0).min(1.0), |x, y| band.at(x + 4.0, y + 4.0))
}

// ---------------------------------------------------------------- edges

/// What an edge separates and the trim along it
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trim {
    /// A floor's far end: dark line on whatever is behind it
    Floor,
    /// The top of a step: white nosing with a dark line under it
    Nosing,
    /// The bottom of a lintel or a door
    Lintel,
    Ceiling,
    /// A wall's baseboard, molding and rail
    Base,
    Molding,
    Rail,
}

/// Every kind of edge: trim, what is above it and what is below it
pub fn combo(n: usize) -> (Trim, Band, Band) {
    let gap = |u: usize| match u {
        0 => Band::White,
        _ => Band::Boards { at: (u - 1) as f64 * 2.0, every: FAR, gap: 1.0 },
    };
    let stripe = |u: usize| match u {
        0..=7 => stripes(u / 4 * 8 + u % 4 * 2),
        8 => stripes(16),
        _ => Band::Halftone,
    };
    match n {
        0 => (Trim::Floor, Band::Mid, Band::Mid),
        1 => (Trim::Nosing, Band::Mid, Band::Mid),
        2 => (Trim::Lintel, Band::Mid, Band::Mid),
        3 => (Trim::Ceiling, Band::Mid, Band::Mid),
        4 => (Trim::Base, Band::Mid, Band::Mid),
        5..=9 => (Trim::Base, gap(n - 5), Band::Mid),
        10 => (Trim::Molding, Band::Mid, Band::Mid),
        11..=20 => (Trim::Molding, Band::Mid, stripe(n - 11)),
        21 => (Trim::Rail, Band::Mid, Band::White),
        22..=25 => {
            let at = (n - 22) as f64 * 2.0;
            (Trim::Rail, Band::Seam { at, wide: 1.0 }, gap(n - 21))
        }
        _ => (Trim::Rail, stripe(n - 26), Band::Mid),
    }
}
pub const COMBOS: usize = 36;

/// Dark and white pixels of a trim
fn thickness(trim: Trim, dist: usize) -> (f64, f64) {
    let dark = if dist == 0 { 2.0 } else { 1.0 };
    let white = match trim {
        Trim::Floor | Trim::Ceiling => 0.0,
        _ => [4.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0][dist],
    };
    (dark, white)
}

/// Pixels a trim takes above and below its line
pub fn reach(combo_: usize, dist: usize) -> (i32, i32) {
    let trim = combo(combo_).0;
    let (dark, white) = thickness(trim, dist);
    let both = (dark + white) as i32;
    match trim {
        Trim::Floor | Trim::Lintel | Trim::Base => (both, 0),
        Trim::Nosing | Trim::Ceiling | Trim::Molding => (0, both),
        Trim::Rail => (white as i32, dark as i32),
    }
}

/// `rise`: 0..=34. `y`: the line's height at the tile's middle, in pixels from the tile's top.
/// The palette is the upper surface's when y >= 4.
pub fn edge(kind: usize, dist: usize, rise: usize, y: i32) -> Tile {
    let (trim, above, below) = combo(kind);
    let (dark, white) = thickness(trim, dist);
    let fog = fog_at(EDGE_Z[dist]);
    let lean = RISES[rise.abs_diff(LEVEL)] * (rise as f64 - LEVEL as f64).signum() / 8.0;
    // Steep lines keep their thickness across, but not more than twice as tall.
    let run = (1.0 + lean * lean).sqrt().min(2.0);
    // Mid belongs to a palette; the side drawn in the other one's has to do without.
    let foreign = |m: Mix| if m[2] == 1.0 { half(0, 1) } else { m };
    let own_above = y >= 4;
    // Both sides of a rail are the same wall.
    let shared = trim == Trim::Rail;
    paint(
        |_, _| fog,
        |x, sy| {
            let d = (sy - (y as f64 - 4.0) - lean * x) / run;
            let (a, b) = (above.at(x + 4.0, sy + 4.0), below.at(x + 4.0, sy + 4.0));
            let a = if own_above || shared { a } else { foreign(a) };
            let b = if !own_above || shared { b } else { foreign(b) };
            let (dark_at, white_at) = match trim {
                Trim::Floor => (-dark..0.0, 0.0..0.0),
                Trim::Ceiling => (0.0..dark, 0.0..0.0),
                Trim::Nosing => (white..white + dark, 0.0..white),
                Trim::Molding => (0.0..dark, dark..dark + white),
                Trim::Lintel | Trim::Base => (-dark..0.0, -dark - white..-dark),
                Trim::Rail => (0.0..dark, -white..0.0),
            };
            if dark_at.contains(&d) {
                solid(3)
            } else if white_at.contains(&d) {
                solid(1)
            } else if d < 0.0 {
                a
            } else {
                b
            }
        },
    )
}

// ---------------------------------------------------------------- the heart border

/// Widths of the border's hearts in pixels, and how squeezed they come
pub const HEARTS: [f64; 8] = [6.0, 7.5, 9.5, 12.0, 15.0, 19.0, 23.0, 28.0];
pub const SQUEEZE: [f64; 2] = [0.9, 0.55];
/// Height units a heart is wide
pub const HEART_WIDE: f64 = 15.0;

fn heart(x: f64, y: f64) -> bool {
    // x, y in half widths, y down; plump, with a soft tip
    let (x, y) = (x.abs(), y);
    let lobe = (x - 0.5).powi(2) + (y + 0.33).powi(2) < 0.265;
    let body = y > -0.33 && y < 0.92 && x < 1.0 - ((y + 0.33) / 1.25).powf(1.5) * 0.98;
    lobe || body && y > -0.45
}

/// The part of a white heart on a seam that shows in a tile, if any of the heart does. `dx` and `dy`:
/// from the tile's corner to the seam's left edge and the heart's middle
pub fn heart_tile(size: usize, squeeze: usize, dx: i32, dy: i32) -> Option<Tile> {
    let r = HEARTS[size] / 2.0;
    let z = z_of_s(S_OCT * (HEARTS[size] / HEART_WIDE).log2() + S_BIAS);
    let wide = if z < 1.0 { 2.0 } else { 1.0 };
    let seam = Band::Seam { at: dx as f64, wide };
    let shows = |x: f64, y: f64| {
        let x = x + 4.0 - dx as f64 - wide / 2.0;
        heart(x / r / SQUEEZE[squeeze], (y + 4.0 - dy as f64) / r)
    };
    let alone = paint(|_, _| 0.0, |x, y| solid(if shows(x, y) { 1 } else { 2 }));
    let hung = |x: f64, y: f64| if shows(x, y) { solid(1) } else { seam.at(x + 4.0, y + 4.0) };
    alone.contains(&1).then(|| paint(|_, _| fog_at(z), hung))
}

// ---------------------------------------------------------------- floors and ceilings

/// View angle classes in a quarter turn
pub const ANGLES: usize = 8;
/// Rows closer to the horizon are too far away for a pattern.
pub const PLAIN_ROWS: usize = 3;
/// Offsets of a line that are told apart; state 0 is "no line near".
pub const STATES: usize = 16;

/// Everything that decides how a floor or ceiling pattern lies in a tile
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub ceil: bool,
    /// Tiles from the horizon
    pub row: usize,
    pub height: f64,
    pub angle: usize,
    pub col: usize,
}

/// How a tile's pixels map to the pattern: units per pixel right and down, for both line families
pub struct Lay {
    n: [(f64, f64); 2],
    pub len: [f64; 2],
    yc: f64,
}

/// Half the width of what repeats, and its period, in height units: grout lines or lamps.
fn motif(ceil: bool) -> (f64, f64) {
    if ceil {
        (10.5, 64.0)
    } else {
        (1.0, 32.0)
    }
}

/// Units per pixel along a line's normal come in classes, so tables can be shared.
pub const SPREADS: usize = 16;
pub fn spread(class: usize) -> f64 {
    0.36 * 1.19f64.powi(class as i32)
}
pub fn spread_class(len: f64) -> usize {
    (0..SPREADS).min_by(|&a, &b| (spread(a) / len).ln().abs().total_cmp(&(spread(b) / len).ln().abs())).unwrap()
}

/// Pixels between two states
fn stride(ceil: bool, len: f64) -> f64 {
    ((motif(ceil).0 / len + 5.7) / 7.0).max(1.0)
}

/// State of a line family for a position in the pattern
pub fn state(ceil: bool, class: usize, units: f64) -> usize {
    let len = spread(class);
    let k = (-centered(units, motif(ceil).1) / len / stride(ceil, len)).round();
    if k.abs() > 7.0 {
        0
    } else {
        (k + 8.0) as usize
    }
}

impl Spot {
    pub fn lay(&self) -> Lay {
        let phi = ((self.angle as f64 + 0.5) * 90.0 / ANGLES as f64 - 45.0).to_radians();
        let (s, c) = phi.sin_cos();
        let t = col_t(self.col);
        let yc = self.row as f64 * 8.0 + 4.0;
        let z = self.height * FY / 64.0 / yc;
        let down = if self.ceil { 1.0 } else { -1.0 } * z * 64.0 / yc;
        let n = [(-s * z * 0.5, (c - t * s) * down), (c * z * 0.5, (s + t * c) * down)];
        Lay { n, len: n.map(|n| n.0.hypot(n.1)), yc }
    }

    pub fn tile(&self, lay: &Lay, a: usize, b: usize) -> Tile {
        let (_, period) = motif(self.ceil);
        let at = |state: usize, axis: usize| {
            if state == 0 {
                return period / 2.0;
            }
            let len = spread(spread_class(lay.len[axis]));
            -(state as f64 - 8.0) * stride(self.ceil, len) * lay.len[axis]
        };
        let (u0, v0) = (at(a, 0), at(b, 1));
        let z = |y: f64| {
            self.height * FY / 64.0 / (lay.yc + if self.ceil { -y } else { y }).max(0.5)
        };
        paint(
            |_, y| fog_at(z(y)),
            |x, y| {
                let u = centered(u0 + lay.n[0].0 * x + lay.n[0].1 * y, period).abs();
                let v = centered(v0 + lay.n[1].0 * x + lay.n[1].1 * y, period).abs();
                if self.ceil {
                    match u.max(v) {
                        d if d < 9.0 => solid(1),
                        d if d < 10.5 => solid(3),
                        _ => solid(2),
                    }
                } else if u < 0.9 || v < 0.9 || u + v < 6.0 {
                    solid(1)
                } else {
                    solid(2)
                }
            },
        )
    }
}

/// A floor or ceiling by the horizon, too far away for its pattern
pub fn plain(ceil: bool, row: usize, height: f64) -> Tile {
    let z = |y: f64| {
        height * FY / 64.0 / (row as f64 * 8.0 + 4.0 + if ceil { -y } else { y }).max(0.5)
    };
    paint(|_, y| fog_at(z(y)), |_, _| solid(2))
}
