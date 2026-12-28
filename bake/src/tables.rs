//! Every number the renderer looks up, apart from the tiles: the console gets exactly these.

use crate::{folds, geom::*, paint::*, strips};

/// Keeps the stored log of a ray's direction negative, so that adding it to a scale must carry.
pub const LD_BIAS: i32 = 19;
/// Beyond this scale everything is haze.
pub const S_FAR: usize = 1;
/// Logs of a distance along a floor's axis, in the rows that have a pattern
pub const FAR_LOGS: usize = 576;
/// Gridlines a ray looks up the scale for
pub const GRIDLINES: usize = 13;

// Offsets in a view angle's page, by column
pub const T_OCT: usize = 0; // ray octant, bit 7: the floor pattern's v runs backward
pub const T_M: usize = 32;
pub const T_LX: usize = 64;
pub const T_LY: usize = 96;
pub const T_KX: usize = 128;
pub const T_KY: usize = 160;
pub const T_LU: usize = 192; // log |direction| along the floor pattern's axes
pub const T_LV: usize = 224;

/// Slopes of walls: 64 sizes, then the same falling
const KAPPAS: usize = 64;
/// Screen heights one slope class keeps steps for
pub const STEP_ROWS: usize = 40;

/// Added to the log direction along the floor's axes to keep it positive
const LU_BIAS: f64 = 236.0;
/// Height class of floors and ceilings as far from the eyes as they nearly always are
pub const USUAL: usize = 7;
pub struct Tables {
    /// 256 pages of 256
    pub theta: Vec<u8>,
    /// Edge rise by slope class and screen y / 4
    pub steps: Vec<u8>,
    /// Scale by gridline number and offset
    pub logs: Vec<u8>,
    pub exp_floor: Vec<u8>,
    pub exp_ceil: Vec<u8>,
    pub log_t: Vec<u8>,
    /// Row of a screen y + 24, kept on the screen
    pub row_of: Vec<u8>,
    /// Half an edge's rise, as something to add to a y before looking up its first or last row
    pub first_add: Vec<u8>,
    pub last_add: Vec<u8>,
    /// By scale: edge distance class, haze level
    pub edge_dist: Vec<u8>,
    pub level: Vec<u8>,
    /// Slope class -> row of `grade` * 16; then by scale / 16
    pub lean: Vec<u8>,
    pub grade: Vec<u8>,
    /// Distance along an axis by log, in half units, within the 128 after which the pattern repeats
    pub far: Vec<u8>,
    /// What each row adds to that log
    pub row_log: Vec<usize>,
    /// Height classes: heights over or under the eye, and class * 32 by log height. The last one is
    /// only for water.
    pub heights: [f64; 8],
    pub height_class: Vec<u8>,
    /// Pattern state by [spread][mirrored][position]
    pub states: Vec<u8>,
    /// Log of how stretched a wall is, by half a turn of angles and column
    pub wide: Vec<u8>,
}

pub fn argmin(n: usize, f: impl Fn(usize) -> f64) -> usize {
    (0..n).min_by(|&a, &b| f(a).total_cmp(&f(b))).unwrap()
}

fn kappa(size: usize) -> f64 {
    if size == 0 {
        0.0
    } else {
        0.03 * 1.097f64.powi(size as i32 - 1)
    }
}

pub fn kappa_class(k: f64) -> usize {
    let i = argmin(KAPPAS, |i| (kappa(i) - k.abs()).abs() / (kappa(i) + 0.03));
    if k < 0.0 {
        i + KAPPAS
    } else {
        i
    }
}

fn kappa_value(class: usize) -> f64 {
    kappa(class % KAPPAS) * if class >= KAPPAS { -1.0 } else { 1.0 }
}

impl Tables {
    pub fn new(heights: [f64; 8]) -> Tables {
        let by_scale = |f: &dyn Fn(f64) -> u8| (0..256).map(|s| f(s as f64)).collect::<Vec<u8>>();
        let mut theta = vec![0u8; 65536];
        for angle in 0..256usize {
            let page = &mut theta[angle * 256..][..256];
            for c in 0..COLS {
                let d = col_dir(angle as u8, c);
                let oct = (d.dx < 0.0) as u8 | ((d.dy < 0.0) as u8) << 1 | (!d.x_major as u8) << 2;
                let ld = |l: i32| (l - LD_BIAS).max(-255) as i8 as u8;
                // Floor pattern axes: turn the world back by whole quarters.
                let (du, dv) = match ((angle + 32) >> 6) & 3 {
                    0 => (d.dx, d.dy),
                    1 => (d.dy, -d.dx),
                    2 => (-d.dx, -d.dy),
                    _ => (-d.dy, d.dx),
                };
                let lw =
                    |v: f64| (S_OCT * v.abs().max(1e-6).log2() + LU_BIAS).round().max(0.0) as usize;
                page[T_OCT + c] = oct | ((dv < 0.0) as u8) << 7;
                page[T_M + c] = d.m as u8;
                page[T_LX + c] = ld(d.ldx);
                page[T_LY + c] = ld(d.ldy);
                page[T_KX + c] = kappa_class(d.kx) as u8;
                page[T_KY + c] = kappa_class(d.ky) as u8;
                page[T_LU + c] = lw(du) as u8;
                page[T_LV + c] = lw(dv) as u8;
            }
        }
        let mut steps = Vec::new();
        for class in 0..KAPPAS * 2 {
            for i in 0..STEP_ROWS {
                let y = i as f64 * 4.0 + 1.5;
                let rise = 8.0 * kappa_value(class) * (y - HORIZON as f64) / FX;
                let size = argmin(RISES.len(), |i| (RISES[i] - rise.abs()).abs());
                steps.push(if rise < 0.0 { LEVEL - size } else { LEVEL + size } as u8);
            }
        }
        let logs = (0..GRIDLINES * 256)
            .map(|i| {
                let dist = (i / 256 * 256 + 256 - i % 256) as f64 / 256.0;
                (s_of_z(dist).round().clamp(-(LD_BIAS as f64), 236.0) as i32 + LD_BIAS) as u8
            })
            .collect();
        assert_eq!(S_FAR, s_of_z(HAZE.1).ceil() as usize, "the haze ends elsewhere");
        let half = |rise: usize| (RISES[rise.abs_diff(LEVEL)] / 2.0).ceil() as i32;
        let height = |lh: usize| 2f64.powf((lh as f64 + LH_BIAS) / S_OCT);
        let height_class = (0..256)
            .map(|lh| match log_h(strips::EYE) as usize == lh {
                true => USUAL as u8 * 32,
                _ => argmin(USUAL, |k| (heights[k] / height(lh)).ln().abs()) as u8 * 32,
            })
            .collect();
        let mut states = Vec::new();
        for class in 0..SPREADS {
            for mirrored in [false, true] {
                states.extend((0..256).map(|i| {
                    let q = if mirrored { -(i as f64) - 0.5 } else { i as f64 + 0.5 };
                    state(class, q / 2.0) as u8
                }));
            }
        }
        Tables {
            theta,
            steps,
            logs,
            exp_floor: (0..512).map(|t| (HORIZON + exp_y(t)).min(160) as u8).collect(),
            exp_ceil: (0..512).map(|t| (HORIZON - exp_y(t)).max(0) as u8).collect(),
            log_t: (0..256).map(|h| log_h(h) as u8).collect(),
            row_of: (0..256).map(|y| ((y - 24) >> 3).clamp(0, 19) as u8).collect(),
            first_add: (0..35).map(|r| (24 - half(r)) as u8).collect(),
            last_add: (0..35).map(|r| (23 + half(r)) as u8).collect(),
            edge_dist: by_scale(&|s| {
                let z = z_of_s(s);
                EDGE_BEGINS.iter().filter(|far| z > **far).count() as u8
            }),
            level: by_scale(&|s| {
                let z = z_of_s(s);
                if z < 1.0 {
                    0
                } else {
                    ((fog_at(z) * 15.0).round() as u8 + 1).min(15)
                }
            }),
            lean: (0..KAPPAS * 2)
                .map(|c| {
                    (argmin(8, |i| (i as f64 * 0.45 - kappa_value(c).abs()).abs()) + c / KAPPAS * 8)
                        as u8
                        * 16
                })
                .collect(),
            grade: (0..256)
                .map(|i| {
                    let k = (i >> 4 & 7) as f64 * 0.45 * if i >> 7 != 0 { -1.0 } else { 1.0 };
                    let z = z_of_s((i % 16) as f64 * 16.0 + 8.0);
                    let change = -z * k * 8.0 / FX / (HAZE.1 - HAZE.0);
                    argmin(GRADES.len(), |g| (GRADES[g] - change).abs()) as u8
                })
                .collect(),
            far: (0..FAR_LOGS)
                .map(|i| {
                    let d = 2f64.powf((i as f64 + LH_BIAS - LU_BIAS) / S_OCT) * FY / 76.0;
                    ((d * 2.0).round() as u64 & 127) as u8
                })
                .collect(),
            row_log: (0..10)
                .map(|r| (S_OCT * (76.0 / (r as f64 * 8.0 + 4.0)).log2()).round() as usize)
                .collect(),
            heights,
            height_class,
            states,
            wide: (0..128 * COLS).map(|i| folds::wide(i / COLS, i % COLS)).collect(),
        }
    }

    /// Spread classes of both line families where a row, height class and column meet
    pub fn spreads(&self, angle: usize, row: usize, place: usize) -> [usize; 2] {
        self.spot(false, angle, row, place).lay().len.map(spread_class)
    }

    /// `place`: height class * 32 + column
    pub fn spot(&self, ceil: bool, angle: usize, row: usize, place: usize) -> Spot {
        let class = place / 32;
        Spot { ceil, water: false, row, height: self.heights[class], angle, col: place % 32 }
    }
}
