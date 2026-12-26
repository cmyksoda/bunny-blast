//! Everything that isn't the 3D view, drawn from shapes: the frame, the status bar, the sprites
//! and the title. Pictures are functions from a point to a color role, so they scale.

use crate::paint::Tile;

/// Color roles: 0 background or transparent, 1 white, 2 mid, 3 dark.
type Role = u8;

pub struct Picture { pub w: usize, pub h: usize, pub px: Vec<Role> }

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
            if x < self.w && y < self.h { t[i] = self.px[y * self.w + x]; }
        }
        t
    }
}

fn circle(x: f64, y: f64, cx: f64, cy: f64, r: f64) -> f64 { (x - cx).hypot(y - cy) - r }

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

fn flower(x: f64, y: f64, cx: f64, cy: f64, r: f64) -> f64 {
    let (dx, dy) = (x - cx, y - cy);
    let a = dx.atan2(-dy) * 2.5;
    dx.hypot(dy) - r * (0.78 + 0.22 * a.cos().abs().powf(0.7))
}

/// Grumpy imp; happy once it has been loved. step: which foot is forward.
fn imp(x: f64, y: f64, step: bool, happy: bool) -> Role {
    let line = 0.085;
    let y = y - if happy { 0.02 } else { 0.0 };
    let body = ellipse(x, y, 0.0, 0.12, 0.74, 0.66);
    let horn = |s: f64| capsule(x * s, y, (0.38, -0.42), (0.62, -0.82), 0.15);
    let foot = |s: f64, up: bool| ellipse(x * s, y, 0.34, if up { 0.74 } else { 0.84 }, 0.24, 0.13);
    let shape = body.min(horn(1.0)).min(horn(-1.0)).min(foot(1.0, step)).min(foot(-1.0, !step));
    if shape > 0.0 { return 0; }
    if shape > -line { return 3; }
    let ax = x.abs();
    if happy {
        // Closed smiling eyes and an open smile
        let lid = circle(ax, y, 0.3, 0.06, 0.15).abs() - 0.05;
        if lid < 0.0 && y < 0.05 { return 3; }
        if ellipse(x, y, 0.0, 0.26, 0.15, 0.15) < 0.0 && y > 0.22 { return 3; }
        if ellipse(ax, y, 0.5, 0.28, 0.13, 0.08) < 0.0 { return 1; }
    } else {
        let brow = capsule(ax, y, (0.1, -0.1), (0.46, -0.3), 0.055);
        if brow < 0.0 { return 3; }
        if circle(ax, y, 0.25, 0.08, 0.1) < 0.0 { return 3; }
        if circle(ax, y, 0.28, 0.06, 0.2) < 0.0 { return 1; }
        let pout = circle(x, y, 0.0, 0.56, 0.17).abs() - 0.045;
        if pout < 0.0 && y < 0.48 { return 3; }
    }
    if circle(x, y, -0.36, -0.22, 0.1) < 0.0 && !happy { return 1; }
    if ax > 0.42 && y < -0.5 { return 1; }
    2
}

fn outlined(d: f64, line: f64) -> Option<Role> {
    if d > 0.0 { Some(0) } else if d > -line { Some(3) } else { None }
}

fn heart_item(x: f64, y: f64) -> Role {
    if let Some(r) = outlined(heart(x, y, 0.0, 0.05, 0.92), 0.15) { return r; }
    if ellipse(x, y, -0.4, -0.35, 0.18, 0.14) < 0.0 { 1 } else { 2 }
}

fn star_item(x: f64, y: f64) -> Role {
    if let Some(r) = outlined(star(x, y, 0.0, 0.05, 0.98), 0.16) { return r; }
    if ellipse(x, y, -0.2, -0.2, 0.16, 0.12) < 0.0 { 1 } else { 2 }
}

/// Little burst of hearts around a loved imp.
fn sparkle(x: f64, y: f64) -> Role {
    let d = heart(x, y, -0.45, 0.2, 0.4).min(heart(x, y, 0.4, -0.35, 0.5));
    if d > 0.0 { 0 } else if d > -0.09 { 3 } else { 2 }
}

/// The wand in its paw. x in -1..1 over 32 pixels, y over 48. `flash`: just fired.
fn wand(x: f64, y: f64, flash: bool) -> Role {
    let (hx, hy, r) = if flash { (0.0, -0.86, 0.62) } else { (0.0, -0.8, 0.52) };
    let tip = heart(x, y, hx, hy, r);
    if flash {
        for (dx, dy) in [(-0.8, -1.2), (0.8, -1.25), (-0.78, -0.35), (0.8, -0.4)] {
            if circle(x, y, dx, dy, 0.11) < 0.0 { return 1; }
        }
    }
    if tip < 0.0 {
        if tip > -0.09 { return 3; }
        return if ellipse(x, y, hx - 0.22, hy - 0.2, 0.12, 0.09) < 0.0 || flash && heart(x, y, hx, hy, r * 0.5) < 0.0 { 1 } else { 2 };
    }
    let paw = ellipse(x, y, 0.0, 1.0, 0.66, 0.44).min(ellipse(x, y, 0.0, 1.5, 0.56, 0.6));
    if paw < 0.0 {
        let toe = (x.abs() - 0.22).abs() < 0.045 && y < 0.95 && y > 0.6;
        return if paw > -0.09 || toe { 3 } else { 1 };
    }
    let stick = capsule(x, y, (0.0, -0.4), (0.0, 1.2), 0.15);
    if stick < 0.0 { return if stick > -0.075 { 3 } else if ((y * 5.0 + x).floor() as i32) & 1 == 0 { 1 } else { 2 }; }
    let bow = ellipse(x.abs(), y, 0.26, -0.22, 0.2, 0.15);
    if bow < 0.0 { return if bow > -0.07 { 3 } else { 1 }; }
    0
}

/// Status bar bunny, white with pink ears and a bow. mood: 0 calm, 1 happy, 2 ouch, 3 sad.
fn bunny(x: f64, y: f64, mood: usize) -> Role {
    let ear = |s: f64, w: f64| ellipse(x * s + 0.0, y, 0.34, -0.6, w, 0.42 + (w - 0.2));
    let head = ellipse(x, y, 0.0, 0.34, 0.8, 0.6);
    let ears = ear(1.0, 0.24).min(ear(-1.0, 0.24));
    let bow = ellipse((x - 0.42).abs(), y, 0.2, -0.12, 0.2, 0.17).min(circle(x, y, 0.42, -0.12, 0.1));
    if bow < 0.0 { return if bow > -0.06 { 3 } else { 2 }; }
    let d = head.min(ears);
    if d > 0.0 { return 0; }
    if d > -0.075 && !(head < -0.075 || ears < -0.075) { return 3; }
    if head > -0.03 && ear(1.0, 0.1).min(ear(-1.0, 0.1)) < 0.0 { return 2; }
    let ax = x.abs();
    match mood {
        1 => if circle(ax, y, 0.36, 0.36, 0.14).abs() < 0.05 && y < 0.34 { return 3; },
        2 => {
            let (ex, ey) = (ax - 0.36, y - 0.3);
            if (ex.abs() < 0.16 && ey.abs() < 0.13) && (ey.abs() - (ex + 0.12) * 0.55).abs() < 0.06 { return 3; }
        }
        _ => if ellipse(ax, y, 0.36, 0.3, 0.085, 0.125) < 0.0 { return 3; },
    }
    if ellipse(ax, y, 0.58, 0.52, 0.12, 0.075) < 0.0 { return 2; }
    if ellipse(x, y, 0.0, 0.46, 0.07, 0.05) < 0.0 { return 2; }
    let mouth = match mood {
        1 => ellipse(x, y, 0.0, 0.6, 0.13, 0.13) < 0.0 && y > 0.57,
        2 | 3 => circle(x, y, 0.0, 0.76, 0.12).abs() < 0.04 && y < 0.7,
        _ => circle(ax, y, 0.09, 0.56, 0.09).abs() < 0.04 && y > 0.57,
    };
    if mouth { return 3; }
    if mood == 3 && ellipse(x, y, 0.5, 0.5, 0.06, 0.1) < 0.0 { return 2; }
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
    for y in 0..7 { for (x, b) in g[y].bytes().enumerate() { if b == b'#' { t[y * 8 + x + 1] = 3; } } }
    t
}

/// 16x16 digit: chunky, white rim, dark outline.
fn digit(n: usize) -> Picture {
    let g = glyph(char::from(b'0' + n as u8));
    let on = |x: i32, y: i32| (0..7).contains(&y) && (0..5).contains(&x) && g[y as usize].as_bytes()[x as usize] == b'#';
    let mut px = vec![0; 256];
    for y in 0..16i32 {
        for x in 0..16i32 {
            let ink = |x: i32, y: i32| on((x - 3).div_euclid(2), (y - 1).div_euclid(2));
            let near = (-1..=1).any(|j| (-1..=1).any(|i| ink(x + i, y + j)));
            px[(y * 16 + x) as usize] = if ink(x, y) { if ink(x, y - 1) { 2 } else { 1 } } else if near { 3 } else { 0 };
        }
    }
    Picture { w: 16, h: 16, px }
}

/// Lace around the view. Drawn as the 256x240 screen it decorates, then cut into tiles.
fn frame_px(x: i32, y: i32) -> Role {
    let (vx0, vx1, vy0, vy1) = (16, 240, 16, 176);
    if (vx0..vx1).contains(&x) && (vy0..vy1).contains(&y) { return 0; }
    let dx = if x < vx0 { vx0 - 1 - x } else if x >= vx1 { x - vx1 } else { -1 };
    let dy = if y < vy0 { vy0 - 1 - y } else if y >= vy1 { y - vy1 } else { -1 };
    let depth = dx.max(dy);
    if depth == 0 { return 3; }
    if depth <= 2 { return 1; }
    // Scallops, 16 pixels each, with an eyelet in the middle
    let along = if dx > dy { y } else { x };
    let a = (along.rem_euclid(16)) as f64 - 7.5;
    let d = a.hypot(depth as f64 - 2.0);
    if d < 1.7 && depth > 2 { 2 } else if d < 7.6 { 1 } else if d < 8.8 { 2 } else { 0 }
}

/// Tiles for the misc bank and where the status bar and frame use them.
pub struct Misc {
    pub tiles: Vec<Tile>,
    /// Tile and palette for the 32x26 cells around and below the view.
    pub screen: Vec<(u8, u8)>,
    pub digits: u8,
    pub faces: u8,
    pub letters: Vec<(char, u8)>,
}

pub fn misc(first: &[Tile]) -> Misc {
    let mut tiles = first.to_vec();
    let mut add = |t: Tile, tiles: &mut Vec<Tile>| -> u8 {
        if let Some(i) = tiles.iter().position(|o| *o == t) { return i as u8; }
        tiles.push(t);
        (tiles.len() - 1) as u8
    };
    let blank = add([0; 64], &mut tiles);
    let mut screen = vec![(blank, 0); 32 * 26];
    for ty in 0..26 {
        for tx in 0..32 {
            let mut t = [0; 64];
            for i in 0..64 { t[i] = frame_px((tx * 8 + i % 8) as i32, (ty * 8 + i / 8) as i32); }
            if ty < 24 { screen[ty * 32 + tx] = (add(t, &mut tiles), 0); }
        }
    }
    // Digits and faces need their numbers in a row, so they skip the search for twins.
    let digits = tiles.len() as u8;
    for n in 0..10 {
        let d = digit(n);
        for q in 0..4 { tiles.push(d.tile(q % 2, q / 2)); }
    }
    let faces = tiles.len() as u8;
    for mood in 0..4 {
        let p = Picture::draw(32, 32, |x, y| bunny(x, y, mood));
        for q in 0..16 { tiles.push(p.tile(q % 4, q / 4)); }
    }
    let letters: Vec<(char, u8)> = GLYPHS.iter().map(|g| (g.0, add(letter(g.0), &mut tiles))).collect();
    let icon = |f: &dyn Fn(f64, f64) -> Role| Picture::draw(16, 16, f);
    let mut place = |tx: usize, ty: usize, p: &Picture, pal: u8, tiles: &mut Vec<Tile>| {
        for y in 0..p.h / 8 { for x in 0..p.w / 8 { screen[(ty + y) * 32 + tx + x] = (add(p.tile(x, y), tiles), pal); } }
    };
    place(3, 23, &icon(&heart_item), 0, &mut tiles);
    place(22, 23, &icon(&star_item), 3, &mut tiles);
    for (tx, pal) in [(5, 0), (7, 0), (24, 3), (26, 3)] { place(tx, 23, &digit(0), pal, &mut tiles); }
    let face = Picture::draw(32, 32, |x, y| bunny(x, y, 0));
    place(14, 22, &face, 0, &mut tiles);
    assert!(tiles.len() <= 256, "misc bank holds 256 tiles, not {}", tiles.len());
    Misc { tiles, screen, digits, faces, letters }
}

/// A sprite picture: columns x rows of 8x16 sprites, patterns stored column by column.
pub struct Sprite { pub name: &'static str, pub cols: usize, pub rows: usize, pub first: usize }

/// All sprite patterns, two tiles each, and where every picture starts.
pub fn sprites() -> (Vec<Tile>, Vec<Sprite>) {
    let mut tiles = vec![[0u8; 64]; 2];
    let mut list = Vec::new();
    let mut add = |name: &'static str, w: usize, h: usize, pad: usize, f: &dyn Fn(f64, f64) -> Role| {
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
    for (size, a, b, c) in [(48, "imp48a", "imp48b", "imp48c"), (32, "imp32a", "imp32b", "imp32c"), (24, "imp24a", "imp24b", "imp24c"),
        (16, "imp16a", "imp16b", "imp16c"), (8, "imp8a", "imp8b", "imp8c")] {
        add(a, size, size, 0, &|x, y| imp(x, y, false, false));
        add(b, size, size, 0, &|x, y| imp(x, y, true, false));
        add(c, size, size, 0, &|x, y| imp(x, y, false, true));
    }
    for (size, h, s) in [(24, "heart24", "star24"), (16, "heart16", "star16"), (8, "heart8", "star8")] {
        add(h, size, size, 0, &heart_item);
        add(s, size, size, 0, &star_item);
    }
    add("sparkle", 24, 24, 0, &sparkle);
    add("wand", 32, 48, 0, &|x, y| wand(x, y, false));
    add("wandfire", 32, 48, 0, &|x, y| wand(x, y, true));
    add("aim", 8, 8, 0, &|x, y| { let d = heart(x, y, 0.0, 0.0, 0.9); if d > 0.0 { 0 } else if d > -0.35 { 3 } else { 1 } });
    assert!(tiles.len() <= 512, "sprite bank holds 512 tiles, not {}", tiles.len());
    (tiles, list)
}

// ---------------------------------------------------------------- title

/// One pixel of the title: palette group and role. Groups match the background palettes.
fn title_px(x: f64, y: f64) -> (u8, Role) {
    // The logo: five fat letters along a gentle arc
    let bend = |lx: f64| y - 84.0 - 9.0 * ((lx - 128.0) / 100.0).powi(2);
    let r = 11.5;
    let (cb, cl, co1, co2, cm) = (40.0, 80.0, 114.0, 159.0, 211.0);
    let letters = {
        let b = {
            let (px, py) = (x - cb, bend(cb));
            let stem = capsule(px, py, (-11.0, -26.0), (-11.0, 26.0), r);
            let bowl = |cy: f64, rr: f64| (((px + 6.0).max(0.0) * 0.95).hypot(py - cy) - rr).abs() - r * 0.82;
            stem.min(bowl(-14.0, 14.0)).min(bowl(14.0, 16.0))
        };
        let l = {
            let (px, py) = (x - cl, bend(cl));
            capsule(px, py, (-8.0, -26.0), (-8.0, 26.0), r).min(capsule(px, py, (-8.0, 26.0), (8.0, 26.0), r))
        };
        let o = |c: f64| flower(x, bend(c) + 0.0, c, 4.0, 31.0);
        let m = {
            let (px, py) = (x - cm, bend(cm));
            capsule(px, py, (-20.0, 26.0), (-17.0, -25.0), r).min(capsule(px, py, (20.0, 26.0), (17.0, -25.0), r))
                .min(capsule(px, py, (-17.0, -25.0), (0.0, 8.0), r)).min(capsule(px, py, (17.0, -25.0), (0.0, 8.0), r))
        };
        [(b, 0u8), (l, 0), (o(co1), 3), (o(co2), 3), (m, 0)]
    };
    let mut best = (f64::MAX, 0u8, 0usize);
    for (i, (d, pal)) in letters.iter().enumerate() { if *d < best.0 { best = (*d, *pal, i); } }
    let (d, pal, i) = best;
    if d < 7.0 {
        // Thick white sticker rim, then a dark outline, then the letter
        if d > 5.6 { return (0, 2); }
        if d > 1.8 { return (0, 1); }
        if d > -0.6 { return (if pal == 3 { 3 } else { 0 }, 3); }
        if pal == 3 {
            let c = if i == 2 { co1 } else { co2 };
            let (px, py) = (x - c, bend(c) - 4.0);
            let mid = px.hypot(py);
            if mid < 11.0 {
                // The flower's face
                if mid > 9.6 { return (3, 3); }
                if circle(px.abs(), py, 4.0, -1.5, 1.5) < 0.0 { return (3, 3); }
                if circle(px, py, 0.0, 1.0, 3.6).abs() < 0.8 && py > 2.0 { return (3, 3); }
                return (3, 1);
            }
            if ellipse(px, py, -13.0, -15.0, 5.0, 3.2) < 0.0 { return (3, 1); }
            return (3, 2);
        }
        // Shine along the top left of each stroke
        if d < -3.2 && d > -6.0 {
            let up = letters_gradient(x, y, &bend, i, r);
            if up { return (0, 1); }
        }
        return (0, 2);
    }

    // Hills, clouds and drifting hearts behind it
    let hill = |cx: f64, cy: f64, rx: f64, ry: f64| ((x - cx) / rx).hypot((y - cy) / ry) < 1.0;
    let checks = |a: f64| ((x / a).floor() + ((y - 160.0) / a).floor()) as i64 & 1 == 0;
    if hill(196.0, 262.0, 130.0, 62.0) { return (1, if checks(8.0) { 1 } else { 2 }); }
    if hill(60.0, 262.0, 150.0, 80.0) { return (2, if checks(8.0) { 1 } else { 2 }); }
    let cloud = |cx: f64, cy: f64, s: f64| {
        circle(x, y, cx, cy, 11.0 * s).min(circle(x, y, cx - 13.0 * s, cy + 4.0 * s, 8.0 * s))
            .min(circle(x, y, cx + 14.0 * s, cy + 3.0 * s, 9.0 * s)).max(y - cy - 10.0 * s)
    };
    let c = cloud(48.0, 30.0, 1.0).min(cloud(206.0, 26.0, 1.2)).min(cloud(128.0, 22.0, 0.8));
    if c < 0.0 { return (0, 1); }
    for (hx, hy, hr) in [(20.0, 62.0, 5.0), (238.0, 60.0, 6.0), (96.0, 32.0, 4.0), (168.0, 34.0, 5.0), (24.0, 146.0, 6.0), (232.0, 146.0, 5.0)] {
        if heart(x, y, hx, hy, hr) < 0.0 { return (0, 2); }
    }
    (0, 0)
}

/// True where a letter's edge faces up and to the left, for the shine.
fn letters_gradient(x: f64, y: f64, bend: &dyn Fn(f64) -> f64, i: usize, r: f64) -> bool {
    let _ = (bend, r);
    let c = [40.0, 80.0, 114.0, 159.0, 211.0][i];
    // A slanted band near each stroke's upper left reads as gloss on a balloon.
    let (px, py) = (x - c, y - 84.0);
    (px - 0.4 * py).rem_euclid(200.0) > 100.0 && py < 8.0 || py < -22.0 && px < 0.0
}

/// Title as 32x30 cells: a tile and a palette each, unique tiles numbered across CHR banks.
pub fn title() -> (Vec<Tile>, Vec<(u16, u8)>) {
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
            for (p, r) in px { if r >= 2 { count[p as usize] += 1; } }
            let pal = (0..4).max_by_key(|&p| (count[p], 4 - p)).unwrap() as u8;
            let t: Tile = px.map(|(_, r)| r);
            let n = tiles.iter().position(|o| *o == t).unwrap_or_else(|| { tiles.push(t); tiles.len() - 1 });
            cells.push((n as u16, pal));
        }
    }
    (tiles, cells)
}
