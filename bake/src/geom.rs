//! Integer tables shared by the simulator and the console.
//!
//! Scale is kept as S = S_OCT*log2(pixels per height unit) + S_BIAS. One cell is 64 height
//! units and 256 position units.

pub const COLS: usize = 32;
pub const ROWS: usize = 20;
/// Columns actually drawn; the rest of the screen's width is the frame around the view.
pub const VIEW: std::ops::Range<usize> = 2..30;
pub const HORIZON: i32 = 80;
pub const FX: f64 = 128.0;
/// Taller than FX because NES pixels are 8:7.
pub const FY: f64 = 146.0;
pub const S_OCT: f64 = 45.0;
pub const S_BIAS: f64 = 103.0;
/// Log heights start here, so they fit a byte: the smallest height told apart is 2.6 units.
pub const LH_BIAS: f64 = 62.0;

pub fn s_of_z(z: f64) -> f64 {
    S_OCT * (FY / (64.0 * z)).log2() + S_BIAS
}

pub fn px_per_unit(s: f64) -> f64 {
    2f64.powf((s - S_BIAS) / S_OCT)
}

/// Distance in cells of something at scale `s`
pub fn z_of_s(s: f64) -> f64 {
    FY / 64.0 / px_per_unit(s)
}

pub fn col_t(c: usize) -> f64 {
    (c as f64 * 8.0 + 4.0 - 128.0) / 128.0
}

/// Log of a height above or below the eye; 0 is kept for "not on this side".
pub fn log_h(h: i32) -> i32 {
    if h <= 0 {
        0
    } else {
        ((S_OCT * (h as f64).log2() - LH_BIAS).round() as i32).clamp(1, 255)
    }
}

/// Screen offset from the horizon for S + log height.
pub fn exp_y(t: i32) -> i32 {
    2f64.powf((t as f64 + LH_BIAS - S_BIAS) / S_OCT).round().min(127.0) as i32
}

#[derive(Clone, Copy, Debug)]
pub struct ColDir {
    pub dx: f64,
    pub dy: f64,
    /// S_OCT*log2|dx|, S_OCT*log2|dy|
    pub ldx: i32,
    pub ldy: i32,
    /// Slope factors for x- and y-faces: d(screen y)/d(screen x) = k*(y-HORIZON)/FX.
    pub kx: f64,
    pub ky: f64,
    pub x_major: bool,
    /// |minor/major| in 0.8
    pub m: i32,
}

/// How a ray that gains `m` across a cell closes in on a line that gains `run`: whether it
/// loses ground to the line, and the shift and factor that turn its distance from the line at the
/// cell's near edge into the place along where they meet. The shift depends on `run` alone.
pub fn closing(run: i32, m: i32) -> (bool, u32, i32) {
    let fastest = run.abs().max((255 - run).abs());
    let shift = (0..).find(|s| fastest >> s <= 256).unwrap();
    (m < run, shift, ((65536 << shift) / (m - run).abs().max(1)).min(65535))
}

pub fn theta_rad(theta: u8) -> f64 {
    theta as f64 * std::f64::consts::TAU / 256.0
}

pub fn col_dir(theta: u8, c: usize) -> ColDir {
    let (s, co) = theta_rad(theta).sin_cos();
    let t = col_t(c);
    let (dx, dy) = (co - t * s, s + t * co);
    let lg = |v: f64| (S_OCT * v.abs().max(1.0 / 512.0).log2()).round() as i32;
    let x_major = dx.abs() >= dy.abs();
    let m = if x_major { dy.abs() / dx.abs() } else { dx.abs() / dy.abs() };
    ColDir {
        dx,
        dy,
        ldx: lg(dx),
        ldy: lg(dy),
        kx: -s / nz(dx),
        ky: co / nz(dy),
        x_major,
        m: ((m * 256.0).round() as i32).min(255),
    }
}

fn nz(v: f64) -> f64 {
    if v.abs() < 1.0 / 512.0 {
        (1.0f64 / 512.0).copysign(v)
    } else {
        v
    }
}
