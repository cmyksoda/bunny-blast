//! Level data: sectors, the cell grid, and the slanted lines that cut cells in two, read from a
//! text file.

use crate::{decor, folds, sky, strips};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat {
    pub pat: u8,
    pub pal: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Sector {
    pub floor: i32,
    pub ceil: i32,
    pub floor_mat: Mat,
    pub ceil_mat: Mat,
    /// Shown on walls, steps up into this sector, and drops down from its ceiling
    pub riser: Mat,
    /// Whether that is a piece of a wall, and not just a color
    pub styled: bool,
    pub solid: bool,
    /// Doors: the ceiling's height once open. 0 for everything else.
    pub lift: i32,
}

pub const WATER: u8 = 1;

impl Sector {
    /// Nothing to see in here, but its side: a wall or a shut door
    pub fn shut(&self) -> bool {
        self.solid || self.lift > 0 && self.ceil == self.floor
    }
    pub fn outside(&self) -> bool {
        !self.solid && self.ceil_mat.pat == sky::PATTERN
    }
    /// Its side is hung with satin.
    pub fn satin(&self) -> bool {
        self.riser.pat == folds::PATTERN
    }
    /// What the colors its design was made in have to be turned by
    pub fn tint(&self) -> u8 {
        self.riser.pal ^ decor::own(self.riser.pat as usize)
    }
    /// Height of the eyes of somebody in here
    pub fn eye(&self) -> i32 {
        self.floor + strips::EYE
    }
}

/// A cell with a slanted line through it. The line may leave the cell before it gets across, so
/// its ends here can lie outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// The line's y at the cell's left and right edge, in 1/256 cells from the cell's corner
    pub y: [i32; 2],
    /// Its x at the cell's top and bottom edge
    pub x: [i32; 2],
    /// Direction of its normal, as a view angle
    pub normal: u8,
    /// Pattern half-lengths used up by one cell in x, and by one in y
    pub pace: [u8; 2],
    /// Whether this cell begins in the middle of a pattern, for both
    half: [bool; 2],
    /// Sectors on the side with smaller y and on the other
    pub sides: [u8; 2],
}

/// How a cut lies for a ray, with "along" and "across" counted in the ray's own direction.
#[derive(Clone, Copy, Debug)]
pub struct Lie {
    /// Where the line is across at the near edge, and how much it gains to the far one
    pub at: i32,
    pub run: i32,
    pub pace: u8,
    /// The pattern is half through at the near edge.
    pub half: bool,
    /// Sectors before the line across, and past it
    pub sides: [u8; 2],
}

impl Lie {
    /// The line gets across the cell without leaving it, so whatever meets it does so inside.
    pub fn stays(&self) -> bool {
        [self.at, self.at + self.run].iter().all(|v| (0..=256).contains(v))
    }
}

/// `at` and `run` of the two full diagonals, which have shorter code of their own
pub const RISING: (i32, i32) = (0, 256);
pub const FALLING: (i32, i32) = (256, -256);

impl Cut {
    fn new(p: [f64; 4], cx: i32, cy: i32, sides: [u8; 2]) -> Cut {
        let slope = (p[3] - p[1]) / (p[2] - p[0]);
        let unit = |v: f64| (v * 256.0).round() as i32;
        let y = |x: i32| unit(p[1] + ((cx + x) as f64 - p[0]) * slope - cy as f64);
        let x = |y: i32| unit(p[0] + ((cy + y) as f64 - p[1]) / slope - cx as f64);
        let steep = slope.abs().max(1.0 / slope.abs());
        // Whole half-lengths a cell, so the pattern continues from one cell to the next
        let short = if steep < 1.4 { 3.0 } else { 2.0 };
        let long = short * steep;
        assert!((long - long.round()).abs() < 0.01, "a slope of {slope} would break patterns");
        let pace = [short as u8, long.round() as u8];
        let pace = if slope.abs() <= 1.0 { pace } else { [pace[1], pace[0]] };
        assert!(p.iter().all(|v| v.fract() == 0.0), "slanted lines go from corner to corner");
        let half = [(cx, p[0], pace[0]), (cy, p[1], pace[1])]
            .map(|(c, from, pace)| (c - from as i32) * pace as i32 % 2 != 0);
        Cut {
            y: [y(0), y(1)],
            x: [x(0), x(1)],
            normal: (1f64.atan2(-slope) * 256.0 / std::f64::consts::TAU).round() as i32 as u8,
            pace,
            half,
            sides,
        }
    }

    /// Octants as in the view tables: x backward, y backward, mostly along y.
    pub fn lie(&self, octant: u8) -> Lie {
        let (neg_x, neg_y, y_major) = (octant & 1 != 0, octant & 2 != 0, octant & 4 != 0);
        let falling = self.y[1] > self.y[0];
        let (mut at, axis, mut swap, back, mirror) = if y_major {
            (self.x, 1, falling, neg_y, neg_x)
        } else {
            (self.y, 0, false, neg_x, neg_y)
        };
        if back {
            at.reverse();
        }
        if mirror {
            at = at.map(|v| 256 - v);
            swap = !swap;
        }
        let [a, b] = self.sides;
        let pace = self.pace[axis];
        let half = self.half[axis] != (back && pace % 2 != 0);
        Lie { at: at[0], run: at[1] - at[0], pace, half, sides: if swap { [b, a] } else { [a, b] } }
    }

    /// No steeper than a diagonal
    pub fn is_flat(&self) -> bool {
        (self.y[1] - self.y[0]).abs() <= 256
    }

    /// The sector at a point of the cell.
    pub fn side(&self, fx: i32, fy: i32) -> u8 {
        let flat = self.is_flat();
        let lie = self.lie(if flat { 0 } else { 4 });
        let (along, across) = if flat { (fx, fy) } else { (fy, fx) };
        let line = lie.at + lie.run.signum() * (lie.run.abs() * along >> 8);
        lie.sides[(across >= line) as usize]
    }
}

pub struct Map {
    pub w: usize,
    pub h: usize,
    /// Sector characters, or CUT and up for the cells in `cuts`
    pub cells: Vec<u8>,
    pub cuts: Vec<Cut>,
    /// By cell character.
    pub sectors: Vec<Sector>,
    /// x, y in 8.8 cells, view angle
    pub start: (i32, i32, u8),
    /// kind (1 imp, 2 heart, 3 star), x, y in 8.8 cells
    pub things: Vec<(u8, i32, i32)>,
}

/// Walls and doors: a design, and the color of its paper. In another color than its own, the
/// picture trades colors as well.
const WALLS: [(&str, usize, &str); 8] = [
    ("bunny", decor::BUNNY, "mint"),
    ("icecream", 1 - decor::BUNNY, "strawberry"),
    ("honeybunny", decor::BUNNY, "butter"),
    ("sherbet", 1 - decor::BUNNY, "lavender"),
    ("satin", folds::PATTERN as usize, "strawberry"),
    ("mintsatin", folds::PATTERN as usize, "mint"),
    ("lilacsatin", folds::PATTERN as usize, "lavender"),
    ("buttersatin", folds::PATTERN as usize, "butter"),
];
const FLOORS: [&str; 2] = ["tiles", "water"];
const CEILINGS: [&str; 2] = ["lamps", "sky"];
const COLORS: [&str; 4] = ["strawberry", "mint", "lavender", "butter"];

fn index(list: &[&str], name: &str) -> u8 {
    list.iter().position(|n| *n == name).unwrap_or_else(|| panic!("unknown name in level: {name}"))
        as u8
}

fn style(name: &str) -> Option<Mat> {
    let (_, design, color) = WALLS.iter().find(|w| w.0 == name)?;
    Some(Mat { pat: *design as u8, pal: index(&COLORS, color) })
}

fn mat(patterns: &[&str], text: &str) -> Mat {
    let (pat, color) = text.split_once('/').expect("pattern/color");
    Mat { pat: index(patterns, pat), pal: index(&COLORS, color) }
}

/// Different cut cells a level can have. Cells that look the same share one.
pub const MAX_CUTS: usize = 64;
/// First cell number that means a cut
pub const CUT: u8 = 128;
/// Tallest step the game lets you walk up, and the least room between floor and ceiling
const STEP_UP: i32 = 24;
const HEADROOM: i32 = 50;
/// Half the player's width, in 1/256 cells
const RADIUS: i32 = 80;

impl Map {
    pub fn at(&self, x: i32, y: i32) -> u8 {
        self.cells[y as usize * self.w + x as usize]
    }

    /// The sector at a point, in 8.8 cells.
    pub fn sector_at(&self, x: i32, y: i32) -> u8 {
        match self.at(x >> 8, y >> 8) {
            cut @ CUT.. => self.cuts[(cut - CUT) as usize].side(x & 255, y & 255),
            sector => sector,
        }
    }

    pub fn sector(&self, id: u8) -> &Sector {
        &self.sectors[id as usize]
    }

    pub fn load(path: &str) -> Map {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let none = Mat { pat: 0, pal: 0 };
        let blank = Sector {
            floor: 0,
            ceil: 0,
            floor_mat: none,
            ceil_mat: none,
            riser: none,
            styled: false,
            solid: true,
            lift: 0,
        };
        let mut map = Map {
            w: 0,
            h: 0,
            cells: Vec::new(),
            cuts: Vec::new(),
            sectors: vec![blank; 128],
            start: (0, 0, 0),
            things: Vec::new(),
        };
        let mut slants = Vec::new();
        let mut lines = text.lines().filter(|l| !l.starts_with("# "));
        for line in lines.by_ref() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let num = |i: usize| f[i].parse::<f64>().expect("number");
            match f.first() {
                Some(&"solid") => {
                    let m = style(f[2]).expect("a wall style");
                    map.sectors[f[1].as_bytes()[0] as usize] = Sector { riser: m, ..blank };
                }
                Some(&"open") => {
                    let side = style(f[6]);
                    map.sectors[f[1].as_bytes()[0] as usize] = Sector {
                        floor: num(2) as i32,
                        ceil: num(3) as i32,
                        floor_mat: mat(&FLOORS, f[4]),
                        ceil_mat: mat(&CEILINGS, f[5]),
                        riser: side.unwrap_or_else(|| Mat { pat: 0, pal: index(&COLORS, f[6]) }),
                        styled: side.is_some(),
                        solid: false,
                        lift: f.get(7).map_or(0, |v| v.parse().expect("number")),
                    }
                }
                Some(&"start") => {
                    map.start = ((num(1) * 256.0) as i32, (num(2) * 256.0) as i32, num(3) as u8)
                }
                Some(&"thing") => {
                    let kind = index(&["imp", "heart", "star"], f[1]) + 1;
                    map.things.push((kind, (num(2) * 256.0) as i32, (num(3) * 256.0) as i32));
                }
                Some(&"slant") => slants
                    .push(([num(1), num(2), num(3), num(4)], [5, 6].map(|i| f[i].as_bytes()[0]))),
                Some(&"map") => break,
                Some(other) => panic!("unknown level line: {other}"),
                None => {}
            }
        }
        for row in lines {
            assert!(map.w == 0 || map.w == row.len(), "map row {} is {} wide", map.h, row.len());
            map.w = row.len();
            map.h += 1;
            map.cells.extend(row.bytes());
        }
        assert!(map.w == 24 && map.h == 24, "the ray code's map window needs 24 x 24 cells");
        for (ends, sides) in slants {
            map.cut(ends, sides);
        }
        map.check_reach();
        map
    }

    /// Cuts every cell on the way from one point to another.
    fn cut(&mut self, p: [f64; 4], sides: [u8; 2]) {
        let (dx, dy) = (p[2] - p[0], p[3] - p[1]);
        let mut stops = vec![0.0, 1.0];
        for line in 0..=24 {
            stops.extend([(line as f64 - p[0]) / dx, (line as f64 - p[1]) / dy]);
        }
        stops.retain(|t| (0.0..=1.0).contains(t));
        stops.sort_by(f64::total_cmp);
        stops.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        for pair in stops.windows(2) {
            let t = (pair[0] + pair[1]) / 2.0;
            let (cx, cy) = ((p[0] + dx * t) as i32, (p[1] + dy * t) as i32);
            let at = cy as usize * self.w + cx as usize;
            assert!(sides.contains(&self.cells[at]), "the map shows neither side at {cx},{cy}");
            let cut = Cut::new(p, cx, cy, sides);
            let n = self.cuts.iter().position(|c| *c == cut).unwrap_or(self.cuts.len());
            if n == self.cuts.len() {
                self.cuts.push(cut);
            }
            assert!(n < MAX_CUTS, "more than {MAX_CUTS} kinds of cut cells");
            self.cells[at] = CUT + n as u8;
        }
    }

    /// The game's own rule for walking from one sector into another.
    fn can_step(&self, from: u8, to: u8) -> bool {
        let (here, there) = (self.sector(from), self.sector(to));
        !here.solid
            && !there.solid
            && there.floor - here.floor <= STEP_UP
            && there.ceil.max(there.lift) - there.floor.max(here.floor) >= HEADROOM
    }

    /// Every place the player fits can be reached from the start, on an eighth-cell grid, and the
    /// start can be reached again from there. Things lie where the player can touch them.
    fn check_reach(&self) {
        let side = self.w as i32 * 8;
        let floor = |(x, y): (i32, i32)| self.sector_at(x * 32, y * 32);
        let corners = |(x, y): (i32, i32)| {
            [(-1, -1), (1, -1), (-1, 1), (1, 1)]
                .map(|(a, b)| self.sector_at(x * 32 + a * RADIUS, y * 32 + b * RADIUS))
        };
        let fits = |at| corners(at).iter().all(|c| !self.sector(*c).solid);
        // Only what is ahead can be in the way. Behind, there may still be the edge one came down
        // from.
        let ahead = |from: (i32, i32), to: (i32, i32)| {
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            [-1, 1].map(|side| {
                let (a, b) = if dx != 0 { (dx, side) } else { (side, dy) };
                self.sector_at(to.0 * 32 + a * RADIUS, to.1 * 32 + b * RADIUS)
            })
        };
        let walkable = |back: bool| {
            let mut seen = vec![false; (side * side) as usize];
            let mut todo = vec![(self.start.0 >> 5, self.start.1 >> 5)];
            while let Some((x, y)) = todo.pop() {
                if std::mem::replace(&mut seen[(y * side + x) as usize], true) {
                    continue;
                }
                for next in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                    let (from, to) = if back { (next, (x, y)) } else { ((x, y), next) };
                    if fits(next) && ahead(from, to).iter().all(|c| self.can_step(floor(from), *c))
                    {
                        todo.push(next);
                    }
                }
            }
            seen
        };
        let (there, back) = (walkable(false), walkable(true));
        let inside =
            |i: &i32| (8..side - 8).contains(&(i % side)) && (8..side - 8).contains(&(i / side));
        for i in (0..side * side).filter(inside).filter(|i| fits((i % side, i / side))) {
            let (x, y) = ((i % side) as f64 / 8.0, (i / side) as f64 / 8.0);
            assert!(there[i as usize], "{x},{y} can't be reached");
            assert!(back[i as usize], "there is no way back from {x},{y}");
        }
        for &(_, x, y) in &self.things {
            let near = |i: &i32| (i % side * 32 - x).abs().max((i / side * 32 - y).abs()) <= 64;
            assert!(
                (0..side * side).filter(near).any(|i| there[i as usize]),
                "nobody can get to the thing at {},{}",
                x as f64 / 256.0,
                y as f64 / 256.0
            );
        }
    }
}
