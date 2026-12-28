//! Everything that isn't the 3D view, drawn from shapes: the frame, the status bar, the sprites
//! and the title. Pictures are functions from a point to a color role, so they scale.

use crate::nes;
use crate::paint::Tile;

/// Color roles: 0 background or transparent, 1 white, 2 mid, 3 dark.
type Role = u8;

pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Role>,
}

impl Picture {
    /// Samples `f` over -1..1 (x) and the matching height, 4x4 per pixel, majority wins.
    pub fn draw(w: usize, h: usize, f: impl Fn(f64, f64) -> Role) -> Picture {
        let scale = 2.0 / w as f64;
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let mut votes = [0; 4];
                for i in 0..16 {
                    let sx = (x as f64 + (i % 4) as f64 / 4.0 + 0.125) * scale - 1.0;
                    let sy = (y as f64 + (i / 4) as f64 / 4.0 + 0.125 - h as f64 / 2.0) * scale;
                    votes[f(sx, sy) as usize] += 1;
                }
                // Thin dark lines matter more than their area.
                votes[3] = votes[3] * 5 / 4;
                px.push((0..4).max_by_key(|&i| (votes[i], i)).unwrap() as Role);
            }
        }
        Picture { w, h, px }
    }

    pub fn tile(&self, tx: usize, ty: usize) -> Tile {
        let mut t = [0; 64];
        for i in 0..64 {
            let (x, y) = (tx * 8 + i % 8, ty * 8 + i / 8);
            if x < self.w && y < self.h {
                t[i] = self.px[y * self.w + x];
            }
        }
        t
    }
}

fn circle(x: f64, y: f64, cx: f64, cy: f64, r: f64) -> f64 {
    (x - cx).hypot(y - cy) - r
}

fn ellipse(x: f64, y: f64, cx: f64, cy: f64, rx: f64, ry: f64) -> f64 {
    (((x - cx) / rx).hypot((y - cy) / ry) - 1.0) * rx.min(ry)
}

fn capsule(x: f64, y: f64, a: (f64, f64), b: (f64, f64), r: f64) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy) - r
}

/// Heart, point down, about `r` in radius.
fn heart(x: f64, y: f64, cx: f64, cy: f64, r: f64) -> f64 {
    let (x, y) = ((x - cx).abs() / r, (y - cy) / r);
    let lobe = (x - 0.47).hypot(y + 0.3) - 0.53;
    let side = if y > -0.35 { (x * 0.78 + y * 0.63) - 0.6 } else { 1.0 };
    let side = side.max(-y - 0.35);
    lobe.min(side) * r
}

fn star(x: f64, y: f64, cx: f64, cy: f64, r: f64) -> f64 {
    let (x, y) = (x - cx, y - cy);
    let a = x.atan2(-y).rem_euclid(std::f64::consts::TAU / 5.0) - std::f64::consts::TAU / 10.0;
    let rim = 0.62 + 0.38 * (a.abs() / (std::f64::consts::TAU / 10.0)).powf(1.3);
    x.hypot(y) - r * rim
}

/// Grumpy imp; happy once it has been loved. step: which foot is forward.
fn imp(x: f64, y: f64, step: bool, happy: bool) -> Role {
    let line = 0.085;
    let y = y - if happy { 0.02 } else { 0.0 };
    let body = ellipse(x, y, 0.0, 0.12, 0.74, 0.66);
    let horn = |s: f64| capsule(x * s, y, (0.38, -0.42), (0.62, -0.82), 0.15);
    let foot = |s: f64, up: bool| ellipse(x * s, y, 0.34, if up { 0.74 } else { 0.84 }, 0.24, 0.13);
    let shape = body.min(horn(1.0)).min(horn(-1.0)).min(foot(1.0, step)).min(foot(-1.0, !step));
    if shape > 0.0 {
        return 0;
    }
    if shape > -line {
        return 3;
    }
    let ax = x.abs();
    if happy {
        // Closed smiling eyes and an open smile
        let lid = circle(ax, y, 0.3, 0.06, 0.15).abs() - 0.05;
        if lid < 0.0 && y < 0.05 {
            return 3;
        }
        if ellipse(x, y, 0.0, 0.26, 0.15, 0.15) < 0.0 && y > 0.22 {
            return 3;
        }
        if ellipse(ax, y, 0.5, 0.28, 0.13, 0.08) < 0.0 {
            return 1;
        }
    } else {
        let brow = capsule(ax, y, (0.1, -0.1), (0.46, -0.3), 0.055);
        if brow < 0.0 {
            return 3;
        }
        if circle(ax, y, 0.25, 0.08, 0.1) < 0.0 {
            return 3;
        }
        if circle(ax, y, 0.28, 0.06, 0.2) < 0.0 {
            return 1;
        }
        let pout = circle(x, y, 0.0, 0.56, 0.17).abs() - 0.045;
        if pout < 0.0 && y < 0.48 {
            return 3;
        }
    }
    if circle(x, y, -0.36, -0.22, 0.1) < 0.0 && !happy {
        return 1;
    }
    if ax > 0.42 && y < -0.5 {
        return 1;
    }
    2
}

fn outlined(d: f64, line: f64) -> Option<Role> {
    if d > 0.0 {
        Some(0)
    } else if d > -line {
        Some(3)
    } else {
        None
    }
}

fn heart_item(x: f64, y: f64) -> Role {
    if let Some(r) = outlined(heart(x, y, 0.0, 0.05, 0.92), 0.15) {
        return r;
    }
    if ellipse(x, y, -0.4, -0.35, 0.18, 0.14) < 0.0 {
        1
    } else {
        2
    }
}

fn star_item(x: f64, y: f64) -> Role {
    if let Some(r) = outlined(star(x, y, 0.0, 0.05, 0.98), 0.16) {
        return r;
    }
    if ellipse(x, y, -0.2, -0.2, 0.16, 0.12) < 0.0 {
        1
    } else {
        2
    }
}

/// Little burst of hearts around a loved imp.
fn sparkle(x: f64, y: f64) -> Role {
    let d = heart(x, y, -0.45, 0.2, 0.4).min(heart(x, y, 0.4, -0.35, 0.5));
    if d > 0.0 {
        0
    } else if d > -0.09 {
        3
    } else {
        2
    }
}

/// The wand in its paw, 1 unit = 16 pixels. Two tiles wide, so a big imp still fits on the same
/// lines.
/// `flash`: just fired.
fn wand(x: f64, y: f64, flash: bool) -> Role {
    let (hx, hy, r) = if flash { (0.0, -0.84, 0.5) } else { (0.0, -0.8, 0.46) };
    let tip = heart(x, y, hx, hy, r);
    if flash {
        for (dx, dy) in [(-0.36, -1.36), (0.36, -1.36), (-0.38, -0.34), (0.38, -0.34)] {
            if circle(x, y, dx, dy, 0.11) < 0.0 {
                return 1;
            }
        }
    }
    if tip < 0.0 {
        if tip > -0.09 {
            return 3;
        }
        return if ellipse(x, y, hx - 0.22, hy - 0.2, 0.12, 0.09) < 0.0
            || flash && heart(x, y, hx, hy, r * 0.5) < 0.0
        {
            1
        } else {
            2
        };
    }
    let paw = ellipse(x, y, 0.0, 1.0, 0.5, 0.42).min(ellipse(x, y, 0.0, 1.5, 0.44, 0.6));
    if paw < 0.0 {
        let toe = (x.abs() - 0.17).abs() < 0.04 && y < 0.95 && y > 0.6;
        return if paw > -0.09 || toe { 3 } else { 1 };
    }
    let stick = capsule(x, y, (0.0, -0.4), (0.0, 1.2), 0.15);
    if stick < 0.0 {
        return if stick > -0.075 {
            3
        } else if ((y * 5.0 + x).floor() as i32) & 1 == 0 {
            1
        } else {
            2
        };
    }
    let bow = ellipse(x.abs(), y, 0.26, -0.22, 0.2, 0.15);
    if bow < 0.0 {
        return if bow > -0.07 { 3 } else { 1 };
    }
    0
}

/// Status bar bunny, white with pink ears and a bow. mood: 0 calm, 1 happy, 2 ouch, 3 sad.
fn bunny(x: f64, y: f64, mood: usize) -> Role {
    let ear = |s: f64, w: f64| ellipse(x * s + 0.0, y, 0.34, -0.6, w, 0.42 + (w - 0.2));
    let head = ellipse(x, y, 0.0, 0.34, 0.8, 0.6);
    let ears = ear(1.0, 0.24).min(ear(-1.0, 0.24));
    let bow =
        ellipse((x - 0.42).abs(), y, 0.2, -0.12, 0.2, 0.17).min(circle(x, y, 0.42, -0.12, 0.1));
    if bow < 0.0 {
        return if bow > -0.06 { 3 } else { 2 };
    }
    let d = head.min(ears);
    if d > 0.0 {
        return 0;
    }
    if d > -0.075 && !(head < -0.075 || ears < -0.075) {
        return 3;
    }
    if head > -0.03 && ear(1.0, 0.1).min(ear(-1.0, 0.1)) < 0.0 {
        return 2;
    }
    let ax = x.abs();
    match mood {
        1 => {
            if circle(ax, y, 0.36, 0.36, 0.14).abs() < 0.05 && y < 0.34 {
                return 3;
            }
        }
        2 => {
            let (ex, ey) = (ax - 0.36, y - 0.3);
            if (ex.abs() < 0.16 && ey.abs() < 0.13) && (ey.abs() - (ex + 0.12) * 0.55).abs() < 0.06
            {
                return 3;
            }
        }
        _ => {
            if ellipse(ax, y, 0.36, 0.3, 0.085, 0.125) < 0.0 {
                return 3;
            }
        }
    }
    if ellipse(ax, y, 0.58, 0.52, 0.12, 0.075) < 0.0 {
        return 2;
    }
    if ellipse(x, y, 0.0, 0.46, 0.07, 0.05) < 0.0 {
        return 2;
    }
    let mouth = match mood {
        1 => ellipse(x, y, 0.0, 0.6, 0.13, 0.13) < 0.0 && y > 0.57,
        2 | 3 => circle(x, y, 0.0, 0.76, 0.12).abs() < 0.04 && y < 0.7,
        _ => circle(ax, y, 0.09, 0.56, 0.09).abs() < 0.04 && y > 0.57,
    };
    if mouth {
        return 3;
    }
    if mood == 3 && ellipse(x, y, 0.5, 0.5, 0.06, 0.1) < 0.0 {
        return 2;
    }
    1
}

const GLYPHS: &[(char, [&str; 7])] = &[
    ('A', [".###.", "##.##", "##.##", "#####", "##.##", "##.##", "##.##"]),
    ('B', ["####.", "##.##", "##.##", "####.", "##.##", "##.##", "####."]),
    ('C', [".###.", "##.##", "##...", "##...", "##...", "##.##", ".###."]),
    ('D', ["####.", "##.##", "##.##", "##.##", "##.##", "##.##", "####."]),
    ('E', ["#####", "##...", "##...", "####.", "##...", "##...", "#####"]),
    ('F', ["#####", "##...", "##...", "####.", "##...", "##...", "##..."]),
    ('G', [".###.", "##...", "##...", "##.##", "##.##", "##.##", ".###."]),
    ('H', ["##.##", "##.##", "##.##", "#####", "##.##", "##.##", "##.##"]),
    ('I', ["####.", ".##..", ".##..", ".##..", ".##..", ".##..", "####."]),
    ('J', ["...##", "...##", "...##", "...##", "##.##", "##.##", ".###."]),
    ('K', ["##.##", "##.##", "####.", "###..", "####.", "##.##", "##.##"]),
    ('L', ["##...", "##...", "##...", "##...", "##...", "##...", "#####"]),
    ('M', ["#...#", "##.##", "#####", "#####", "#.#.#", "#...#", "#...#"]),
    ('N', ["##..#", "###.#", "###.#", "#.###", "#.###", "#..##", "#..##"]),
    ('O', [".###.", "##.##", "##.##", "##.##", "##.##", "##.##", ".###."]),
    ('P', ["####.", "##.##", "##.##", "####.", "##...", "##...", "##..."]),
    ('R', ["####.", "##.##", "##.##", "####.", "####.", "##.##", "##.##"]),
    ('S', [".####", "##...", "##...", ".###.", "...##", "...##", "####."]),
    ('T', ["#####", ".##..", ".##..", ".##..", ".##..", ".##..", ".##.."]),
    ('U', ["##.##", "##.##", "##.##", "##.##", "##.##", "##.##", ".###."]),
    ('V', ["##.##", "##.##", "##.##", "##.##", "##.##", ".###.", "..#.."]),
    ('W', ["#...#", "#...#", "#.#.#", "#####", "#####", "##.##", "#...#"]),
    ('Y', ["##.##", "##.##", "##.##", ".###.", ".##..", ".##..", ".##.."]),
    ('0', [".###.", "##.##", "##.##", "##.##", "##.##", "##.##", ".###."]),
    ('1', [".##..", "###..", ".##..", ".##..", ".##..", ".##..", "####."]),
    ('2', [".###.", "##.##", "...##", "..##.", ".##..", "##...", "#####"]),
    ('3', ["####.", "...##", "...##", ".###.", "...##", "...##", "####."]),
    ('4', ["##.##", "##.##", "##.##", "#####", "...##", "...##", "...##"]),
    ('5', ["#####", "##...", "####.", "...##", "...##", "##.##", ".###."]),
    ('6', [".###.", "##...", "####.", "##.##", "##.##", "##.##", ".###."]),
    ('7', ["#####", "...##", "..##.", "..##.", ".##..", ".##..", ".##.."]),
    ('8', [".###.", "##.##", "##.##", ".###.", "##.##", "##.##", ".###."]),
    ('9', [".###.", "##.##", "##.##", ".####", "...##", "...##", ".###."]),
    ('/', ["...##", "...##", "..##.", "..##.", ".##..", "##...", "##..."]),
    ('!', [".##..", ".##..", ".##..", ".##..", ".##..", ".....", ".##.."]),
    ('.', [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."]),
    ('-', [".....", ".....", ".....", "####.", ".....", ".....", "....."]),
];

fn glyph(c: char) -> &'static [&'static str; 7] {
    &GLYPHS.iter().find(|g| g.0 == c).unwrap_or_else(|| panic!("no glyph for {c}")).1
}

/// Small lettering, dark on whatever is behind it.
fn letter(c: char) -> Tile {
    let g = glyph(c);
    let mut t = [0; 64];
    for y in 0..7 {
        for (x, b) in g[y].bytes().enumerate() {
            if b == b'#' {
                t[y * 8 + x + 1] = 3;
            }
        }
    }
    t
}

/// 16x16 digit: chunky, white rim, dark outline.
fn digit(n: usize) -> Picture {
    let g = glyph(char::from(b'0' + n as u8));
    let on = |x: i32, y: i32| {
        (0..7).contains(&y) && (0..5).contains(&x) && g[y as usize].as_bytes()[x as usize] == b'#'
    };
    let mut px = vec![0; 256];
    for y in 0..16i32 {
        for x in 0..16i32 {
            let ink = |x: i32, y: i32| on((x - 3).div_euclid(2), (y - 1).div_euclid(2));
            let near = (-1..=1).any(|j| (-1..=1).any(|i| ink(x + i, y + j)));
            px[(y * 16 + x) as usize] = if ink(x, y) {
                if ink(x, y - 1) {
                    2
                } else {
                    1
                }
            } else if near {
                3
            } else {
                0
            };
        }
    }
    Picture { w: 16, h: 16, px }
}

/// Lace around the view. Drawn as the 256x240 screen it decorates, then cut into tiles.
fn frame_px(x: i32, y: i32) -> Role {
    let (vx0, vx1, vy0, vy1) = (16, 240, 16, 176);
    if (vx0..vx1).contains(&x) && (vy0..vy1).contains(&y) {
        return 0;
    }
    let dx = if x < vx0 {
        vx0 - 1 - x
    } else if x >= vx1 {
        x - vx1
    } else {
        -1
    };
    let dy = if y < vy0 {
        vy0 - 1 - y
    } else if y >= vy1 {
        y - vy1
    } else {
        -1
    };
    let depth = dx.max(dy);
    if depth == 0 {
        return 3;
    }
    if depth <= 2 {
        return 1;
    }
    // Scallops, 16 pixels each, with an eyelet in the middle
    let along = if dx > dy { y } else { x };
    let a = (along.rem_euclid(16)) as f64 - 7.5;
    // Flatter below the view, to leave room for the status bar
    let d = if y < vy1 {
        a.hypot(depth as f64 - 2.0)
    } else if dx < 0 {
        a.hypot((depth as f64 - 2.0) * 1.6)
    } else {
        (dx as f64 - 2.0).hypot((dy as f64 - 3.0) * 1.9)
    };
    if d < 1.7 && depth > 2 {
        2
    } else if d < 7.6 {
        1
    } else if d < 8.8 {
        2
    } else {
        0
    }
}

/// Pixels from the top of tile row 23 to the status bar's digits: midway between the laces.
const HUD_DROP: usize = 2;

/// Little scallops along the cloth's top edge. Only white, which every palette has.
fn trim_px(x: usize, y: usize) -> Role {
    (((x % 8) as f64 - 3.5).hypot(y as f64 - 207.5) < 4.2) as Role
}

/// One row of cloth tiles: the tile and the palette that has its colors.
fn cloth(ty: usize) -> (Tile, u8) {
    let color = |y: usize| {
        nes::CLOTH.iter().rev().find(|s| y >= s.0 + nes::HIDDEN).map_or(nes::HAZE, |s| s.1)
    };
    let colors: Vec<u8> = (0..8).map(|i| color(ty * 8 + i)).collect();
    let pal = nes::BG.iter().position(|p| colors.iter().all(|c| p.contains(c)));
    let pal = pal.expect("a row of cloth needs its colors in one palette");
    let mut t = [0; 64];
    for i in 0..64 {
        t[i] = nes::BG[pal].iter().position(|c| *c == colors[i / 8]).unwrap() as Role;
    }
    (t, pal as u8)
}

/// Tiles for the misc bank and where the status bar and frame use them.
pub struct Misc {
    pub tiles: Vec<Tile>,
    /// Tile and palette for the 32x30 cells around and below the view.
    pub screen: Vec<(u8, u8)>,
    /// The rest of the cloth, for the row after the tile map's last
    pub hem: u8,
    pub digits: u8,
    pub faces: u8,
    pub letters: Vec<(char, u8)>,
}

pub fn misc(first: &[Tile]) -> Misc {
    let mut tiles = first.to_vec();
    let add = |t: Tile, tiles: &mut Vec<Tile>| -> u8 {
        if let Some(i) = tiles.iter().position(|o| *o == t) {
            return i as u8;
        }
        tiles.push(t);
        (tiles.len() - 1) as u8
    };
    let blank = add([0; 64], &mut tiles);
    let (tile, pal) = cloth(30);
    assert_eq!(pal, 0, "that row has the lace's palette");
    let hem = add(tile, &mut tiles);
    let mut screen = vec![(blank, 0); 32 * 30];
    for ty in 0..30 {
        for tx in 0..32 {
            let mut t = [0; 64];
            for i in 0..64 {
                t[i] = frame_px((tx * 8 + i % 8) as i32, (ty * 8 + i / 8) as i32);
            }
            if ty == 25 {
                for i in 0..64 {
                    t[i] = trim_px(tx * 8 + i % 8, ty * 8 + i / 8);
                }
            }
            let (t, pal) = if ty > 25 { cloth(ty) } else { (t, 0) };
            screen[ty * 32 + tx] = (add(t, &mut tiles), pal);
        }
    }
    // Digits and faces need their numbers in a row, so they skip the search for twins.
    let digits = tiles.len() as u8;
    // Everything in the status bar ends in front of the cloth's lace, `drop` pixels down.
    let seated = |p: Picture, drop: usize| {
        let h = (p.h + drop).next_multiple_of(8);
        let px = (0..p.w * h).map(|i| {
            let (x, y) = (i % p.w, i / p.w);
            let own = if y >= drop && y < drop + p.h { p.px[i - drop * p.w] } else { 0 };
            if own == 0 {
                trim_px(x, 208 - h + y)
            } else {
                own
            }
        });
        Picture { w: p.w, h, px: px.collect() }
    };
    for n in 0..10 {
        let d = seated(digit(n), HUD_DROP);
        for q in 0..6 {
            tiles.push(d.tile(q % 2, q / 2));
        }
    }
    let faces = tiles.len() as u8;
    let face = |mood| seated(Picture::draw(32, 32, |x, y| bunny(x, y, mood)), 0);
    for mood in 0..4 {
        let p = face(mood);
        for q in 0..16 {
            tiles.push(p.tile(q % 4, q / 4));
        }
    }
    let letters: Vec<(char, u8)> =
        GLYPHS.iter().map(|g| (g.0, add(letter(g.0), &mut tiles))).collect();
    let icon = |f: &dyn Fn(f64, f64) -> Role| seated(Picture::draw(16, 16, f), HUD_DROP);
    let mut place = |tx: usize, ty: usize, p: &Picture, pal: u8, tiles: &mut Vec<Tile>| {
        for y in 0..p.h / 8 {
            for x in 0..p.w / 8 {
                screen[(ty + y) * 32 + tx + x] = (add(p.tile(x, y), tiles), pal);
            }
        }
    };
    place(3, 23, &icon(&heart_item), 0, &mut tiles);
    place(22, 23, &icon(&star_item), 3, &mut tiles);
    for (tx, pal) in [(5, 0), (7, 0), (24, 3), (26, 3)] {
        place(tx, 23, &seated(digit(0), HUD_DROP), pal, &mut tiles);
    }
    place(14, 22, &face(0), 0, &mut tiles);
    assert!(tiles.len() <= 256, "misc bank holds 256 tiles, not {}", tiles.len());
    Misc { tiles, screen, hem, digits, faces, letters }
}

/// A sprite picture: columns x rows of 8x16 sprites, patterns stored column by column.
pub struct Sprite {
    pub name: &'static str,
    pub cols: usize,
    pub rows: usize,
    pub first: usize,
}

/// All sprite patterns, two tiles each, and where every picture starts.
pub fn sprites() -> (Vec<Tile>, Vec<Sprite>) {
    let mut tiles = vec![[0u8; 64]; 2];
    let mut list = Vec::new();
    let mut add =
        |name: &'static str, w: usize, h: usize, pad: usize, f: &dyn Fn(f64, f64) -> Role| {
            let p = Picture::draw(w, h, f);
            let (cols, rows) = (w.div_ceil(8), (h + pad).div_ceil(16));
            list.push(Sprite { name, cols, rows, first: tiles.len() / 2 });
            let blank = [0u8; 64];
            for c in 0..cols {
                for r in 0..rows * 2 {
                    // `pad` empty rows go on top, so pictures stand on their last row.
                    let top = (rows * 16 - h) / 8;
                    tiles.push(if r < top { blank } else { p.tile(c, r - top) });
                }
            }
        };
    for (size, a, b, c) in [
        (48, "imp48a", "imp48b", "imp48c"),
        (32, "imp32a", "imp32b", "imp32c"),
        (24, "imp24a", "imp24b", "imp24c"),
        (16, "imp16a", "imp16b", "imp16c"),
        (8, "imp8a", "imp8b", "imp8c"),
    ] {
        add(a, size, size, 0, &|x, y| imp(x, y, false, false));
        add(b, size, size, 0, &|x, y| imp(x, y, true, false));
        add(c, size, size, 0, &|x, y| imp(x, y, false, true));
    }
    for (size, h, s) in
        [(24, "heart24", "star24"), (16, "heart16", "star16"), (8, "heart8", "star8")]
    {
        add(h, size, size, 0, &heart_item);
        add(s, size, size, 0, &star_item);
    }
    add("sparkle", 24, 24, 0, &sparkle);
    add("wand", 16, 48, 0, &|x, y| wand(x * 0.5, y * 0.5, false));
    add("wandfire", 16, 48, 0, &|x, y| wand(x * 0.5, y * 0.5, true));
    add("aim", 8, 8, 0, &|x, y| {
        let d = heart(x, y, 0.0, 0.0, 0.9);
        if d > 0.0 {
            0
        } else if d > -0.35 {
            3
        } else {
            1
        }
    });
    assert!(tiles.len() <= 512, "sprite bank holds 512 tiles, not {}", tiles.len());
    (tiles, list)
}

// ---------------------------------------------------------------- title

const TAGLINE: &str = "LOVE THEM UNTIL THEY SMILE";
const START: &str = "PRESS START";

const LOGO_R: f64 = 7.4;

/// Distance to a letter's edge, from its middle. Strokes reach 16 up and down.
fn fat_letter(c: char, x: f64, y: f64) -> f64 {
    let line = |points: &[(f64, f64)]| {
        points.windows(2).map(|w| capsule(x, y, w[0], w[1], LOGO_R)).fold(f64::MAX, f64::min)
    };
    match c {
        'B' => line(&[
            (4.0, -9.0),
            (-1.0, -16.0),
            (-9.0, -16.0),
            (-9.0, 16.0),
            (0.0, 16.0),
            (6.5, 8.5),
            (0.0, 0.0),
            (4.5, -8.0),
        ])
        .min(ellipse(x, y, -2.0, 0.0, 9.0, 16.0)),
        // The bunny herself: ears up, and a round face where the letter bends
        'U' => line(&[(-9.5, -17.0), (-9.5, 4.0)])
            .min(line(&[(9.5, -17.0), (9.5, 4.0)]))
            .min(ellipse(x, y, 0.0, 9.0, 18.5, 14.5)),
        'N' => line(&[(-11.0, 16.0), (-11.0, -16.0), (11.0, 16.0), (11.0, -16.0)]),
        'Y' => {
            line(&[(-12.0, -16.0), (0.0, 1.0), (12.0, -16.0)]).min(line(&[(0.0, 1.0), (0.0, 16.0)]))
        }
        'L' => line(&[(-8.0, -16.0), (-8.0, 16.0), (9.0, 16.0)]),
        'A' => {
            line(&[(-12.0, 16.0), (0.0, -16.0), (12.0, 16.0)]).min(line(&[(-7.0, 7.0), (7.0, 7.0)]))
        }
        'S' => line(&[
            (10.0, -13.0),
            (4.0, -16.0),
            (-4.0, -16.0),
            (-9.5, -11.5),
            (-8.5, -5.0),
            (0.0, -0.5),
            (8.5, 4.5),
            (9.5, 11.0),
            (4.0, 16.0),
            (-4.0, 16.0),
            (-10.0, 13.0),
        ]),
        'T' => line(&[(-12.0, -16.0), (12.0, -16.0)]).min(line(&[(0.0, -16.0), (0.0, 16.0)])),
        other => panic!("the logo has no {other}"),
    }
}

/// What the bunny's face shows over her white fur, 0 for nothing.
fn bunny_letter(x: f64, y: f64) -> Role {
    let ax = x.abs();
    if capsule(ax, y, (9.5, -17.0), (9.5, -6.0), 2.8) < 0.0 {
        return 2;
    }
    if ellipse(ax, y, 6.5, 6.5, 1.9, 2.8) < 0.0 {
        return 3;
    }
    if ellipse(ax, y, 12.0, 12.0, 3.0, 2.0) < 0.0 {
        return 2;
    }
    if ellipse(x, y, 0.0, 10.5, 2.2, 1.5) < 0.0 {
        return 2;
    }
    if circle(ax, y, 2.2, 13.2, 2.2).abs() < 0.75 && y > 13.2 {
        return 3;
    }
    0
}

/// BUNNY in pink over BLAST in purple, as one big sticker.
fn logo_px(x: f64, y: f64) -> Option<(u8, Role)> {
    const ROWS: [(&str, f64, u8, [f64; 5]); 2] = [
        ("BUNNY", 46.0, 0, [39.0, 79.0, 124.0, 168.0, 213.0]),
        ("BLAST", 102.0, 3, [48.0, 85.0, 127.0, 171.0, 214.0]),
    ];
    let mut best = (f64::MAX, ' ', 0, 0.0, 0.0);
    for (word, cy, group, centers) in ROWS {
        for (c, cx) in word.chars().zip(centers) {
            let (px, py) = (x - cx, y - cy - 5.0 * ((cx - 128.0) / 100.0).powi(2));
            let d = fat_letter(c, px, py);
            if d < best.0 {
                best = (d, c, group, px, py);
            }
        }
    }
    let (d, c, group, px, py) = best;
    // White sticker rim, dark outline, then the letter
    if d > 5.8 {
        return None;
    }
    if d > 4.6 {
        return Some((group, 2));
    }
    if d > 1.3 {
        return Some((group, 1));
    }
    if d > -0.9 {
        return Some((group, 3));
    }
    if c == 'U' {
        let role = bunny_letter(px, py);
        return Some((group, if role > 0 { role } else { 1 }));
    }
    let hole = match c {
        'B' => ellipse(px, py, -1.0, -8.0, 2.8, 2.0).min(ellipse(px, py, 0.0, 8.0, 3.4, 2.4)),
        'A' => heart(px, py, 0.0, 5.0, 4.6),
        _ => f64::MAX,
    };
    if hole < 0.0 {
        return Some((group, if c == 'A' { 1 } else { 3 }));
    }
    // Balloon shine near the top left
    let shine = match c {
        'B' => (-12.0, -16.0),
        'L' => (-10.5, -16.0),
        'A' => (-3.0, -15.0),
        'S' => (-6.0, -15.5),
        'T' => (-13.0, -17.0),
        'Y' => (-13.0, -16.0),
        _ => (-13.5, -15.0),
    };
    let long = matches!(c, 'B' | 'L' | 'N');
    let shines = if long {
        capsule(px, py, shine, (shine.0 - 0.8, shine.1 + 3.5), 1.7).min(circle(
            px,
            py,
            shine.0 - 1.0,
            shine.1 + 9.0,
            1.4,
        ))
    } else {
        circle(px, py, shine.0, shine.1, 2.2)
    };
    Some((group, if shines < 0.0 { 1 } else { 2 }))
}

/// The logo for the web page: smooth, see-through around the letters, in the page's own colors.
pub fn logo_sheet(width: usize) -> (usize, usize, Vec<u8>) {
    const SMOOTH: usize = 4;
    const COLORS: [[[u32; 3]; 2]; 2] =
        [[[0xFF, 0x66, 0xCB], [0x60, 0x01, 0x35]], [[0xC5, 0x6F, 0xFF], [0x31, 0x04, 0x99]]];
    let (x0, y0, w, h) = (15.0, 14.0, 226.0, 124.0);
    let zoom = width as f64 / w;
    let height = (h * zoom) as usize;
    let mut out = Vec::with_capacity(width * height * 4);
    for i in 0..width * height {
        let (mut sum, mut inside) = ([0; 3], 0);
        for s in 0..SMOOTH * SMOOTH {
            let at = |p: usize, s: usize| (p as f64 + (s as f64 + 0.5) / SMOOTH as f64) / zoom;
            let (x, y) = (x0 + at(i % width, s % SMOOTH), y0 + at(i / width, s / SMOOTH));
            if let Some((group, role)) = logo_px(x, y) {
                let color = match role {
                    0 | 1 => [255; 3],
                    _ => COLORS[(group == 3) as usize][role as usize - 2],
                };
                (0..3).for_each(|c| sum[c] += color[c]);
                inside += 1;
            }
        }
        out.extend(sum.map(|c| (c / inside.max(1)) as u8));
        out.push((inside * 255 / (SMOOTH * SMOOTH) as u32) as u8);
    }
    (width, height, out)
}

/// One pixel of the title: palette group and role. Groups match the title's palettes.
fn title_px(x: f64, y: f64) -> (u8, Role) {
    for (text, row) in [(TAGLINE, 18), (START, 22)] {
        let x0 = (16 - text.len().div_ceil(2)) as f64 * 8.0;
        let (cx, cy) = (x - x0, y - row as f64 * 8.0);
        if cx >= 0.0 && cy >= 0.0 && cy < 8.0 {
            if let Some(c) = text.chars().nth((cx / 8.0) as usize).filter(|c| *c != ' ') {
                if letter(c)[cy as usize * 8 + cx as usize % 8] == 3 {
                    return (0, 3);
                }
            }
        }
    }
    if let Some(c) = logo_px(x, y) {
        return c;
    }

    // Hills, clouds and drifting hearts behind it
    let hill = |cx: f64, cy: f64, rx: f64, ry: f64| ((x - cx) / rx).hypot((y - cy) / ry) < 1.0;
    let checks = ((x / 8.0).floor() + (y / 8.0).floor()) as i64 & 1 == 0;
    if hill(60.0, 262.0, 150.0, 68.0) {
        return (2, if checks { 1 } else { 2 });
    }
    if hill(196.0, 262.0, 130.0, 60.0) {
        return (1, if checks { 1 } else { 2 });
    }
    let cloud = |cx: f64, cy: f64, s: f64| {
        circle(x, y, cx, cy, 11.0 * s)
            .min(circle(x, y, cx - 13.0 * s, cy + 4.0 * s, 8.0 * s))
            .min(circle(x, y, cx + 14.0 * s, cy + 3.0 * s, 9.0 * s))
            .max(y - cy - 10.0 * s)
    };
    let c = cloud(34.0, 172.0, 0.9).min(cloud(224.0, 176.0, 1.0));
    if c < 0.0 {
        return (0, 1);
    }
    for (hx, hy, hr) in [
        (14.0, 90.0, 6.0),
        (246.0, 112.0, 6.0),
        (18.0, 116.0, 4.5),
        (238.0, 130.0, 4.5),
        (9.0, 16.0, 5.0),
        (246.0, 14.0, 5.0),
        (102.0, 10.0, 4.5),
        (146.0, 10.0, 4.5),
    ] {
        if heart(x, y, hx, hy, hr) < 0.0 {
            return (0, 2);
        }
    }
    (0, 0)
}

/// Title as 32x30 cells: a tile and a palette each, unique tiles numbered across CHR banks.
pub fn title() -> (Vec<Tile>, Vec<(u16, u8)>) {
    // Blank is number 0, as in the misc bank: the MMC5 takes the top line's first tiles from there.
    let mut tiles: Vec<Tile> = vec![[0; 64]];
    let mut cells = Vec::new();
    for ty in 0..30 {
        for tx in 0..32 {
            let mut px = [(0u8, 0u8); 64];
            for i in 0..64 {
                let mut votes = std::collections::BTreeMap::new();
                for k in 0..9 {
                    let x = (tx * 8 + i % 8) as f64 + (k % 3) as f64 / 3.0 + 1.0 / 6.0;
                    let y = (ty * 8 + i / 8) as f64 + (k / 3) as f64 / 3.0 + 1.0 / 6.0;
                    *votes.entry(title_px(x, y)).or_insert(0) += 1;
                }
                px[i] = *votes.iter().max_by_key(|(_, n)| **n).unwrap().0;
            }
            // One palette a tile: the one whose own colors (mid, dark) cover most
            let mut count = [0; 4];
            for (p, r) in px {
                if r >= 2 {
                    count[p as usize] += 1;
                }
            }
            let pal = (0..4).max_by_key(|&p| (count[p], 4 - p)).unwrap() as u8;
            let t: Tile = px.map(|(_, r)| r);
            let n = tiles.iter().rposition(|o| *o == t).unwrap_or_else(|| {
                tiles.push(t);
                tiles.len() - 1
            });
            cells.push((n as u16, pal));
        }
    }
    (tiles, cells)
}
