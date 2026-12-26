//! Level data: sectors and the cell grid, read from a text file.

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
    /// Shown on steps up into this sector and drops down from its ceiling.
    pub riser: Mat,
    pub solid: bool,
    /// Doors: the ceiling's height once open. 0 for everything else.
    pub lift: i32,
}

pub struct Map {
    pub w: usize,
    pub h: usize,
    pub cells: Vec<u8>,
    /// By cell character.
    pub sectors: Vec<Sector>,
    /// x, y in 8.8 cells, view angle
    pub start: (i32, i32, u8),
    /// kind (1 imp, 2 heart, 3 star), x, y in 8.8 cells
    pub things: Vec<(u8, i32, i32)>,
}

const PATTERNS: [&str; 4] = ["stripes", "hearts", "blocks", "quilt"];
const FLOORS: [&str; 2] = ["checks", "gingham"];
const CEILINGS: [&str; 2] = ["stars", "trellis"];
const COLORS: [&str; 4] = ["strawberry", "mint", "lavender", "butter"];

fn index(list: &[&str], name: &str) -> u8 {
    list.iter().position(|n| *n == name).unwrap_or_else(|| panic!("unknown name in level: {name}"))
        as u8
}

fn mat(patterns: &[&str], text: &str) -> Mat {
    let (pat, color) = text.split_once('/').expect("pattern/color");
    Mat { pat: index(patterns, pat), pal: index(&COLORS, color) }
}

impl Map {
    pub fn at(&self, x: i32, y: i32) -> u8 {
        self.cells[y as usize * self.w + x as usize]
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
            solid: true,
            lift: 0,
        };
        let mut map = Map {
            w: 0,
            h: 0,
            cells: Vec::new(),
            sectors: vec![blank; 128],
            start: (0, 0, 0),
            things: Vec::new(),
        };
        let mut lines = text.lines().filter(|l| !l.starts_with("# "));
        for line in lines.by_ref() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let num = |i: usize| f[i].parse::<f64>().expect("number");
            match f.first() {
                Some(&"solid") => {
                    let m = mat(&PATTERNS, f[2]);
                    map.sectors[f[1].as_bytes()[0] as usize] = Sector { riser: m, ..blank };
                }
                Some(&"open") => {
                    map.sectors[f[1].as_bytes()[0] as usize] = Sector {
                        floor: num(2) as i32,
                        ceil: num(3) as i32,
                        floor_mat: mat(&FLOORS, f[4]),
                        ceil_mat: mat(&CEILINGS, f[5]),
                        riser: mat(&PATTERNS, f[6]),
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
        map.check_reach();
        map
    }

    /// The game's own rule for walking from one cell into the next.
    fn can_step(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let (here, there) = (self.sector(self.at(from.0, from.1)), self.sector(self.at(to.0, to.1)));
        !here.solid
            && !there.solid
            && there.floor - here.floor <= 24
            && there.ceil.max(there.lift) - there.floor.max(here.floor) >= 50
    }

    /// Cells that can be walked to from the start or, with `back`, that the start can be walked to from.
    fn walkable(&self, back: bool) -> Vec<bool> {
        let mut seen = vec![false; self.cells.len()];
        let mut todo = vec![(self.start.0 >> 8, self.start.1 >> 8)];
        while let Some((x, y)) = todo.pop() {
            if std::mem::replace(&mut seen[y as usize * self.w + x as usize], true) {
                continue;
            }
            for next in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                let (from, to) = if back { (next, (x, y)) } else { ((x, y), next) };
                if self.can_step(from, to) {
                    todo.push(next);
                }
            }
        }
        seen
    }

    /// Every open cell can be reached on foot and left again, and nothing sits inside a wall.
    fn check_reach(&self) {
        let (there, back) = (self.walkable(false), self.walkable(true));
        for (i, id) in self.cells.iter().enumerate() {
            let (x, y) = (i % self.w, i / self.w);
            let solid = self.sector(*id).solid;
            assert!(solid || there[i], "cell {x},{y} can't be reached");
            assert!(solid || back[i], "there is no way back from cell {x},{y}");
        }
        for (_, x, y) in &self.things {
            assert!(
                !self.sector(self.at(x >> 8, y >> 8)).solid,
                "a thing at {},{} is inside a wall",
                x >> 8,
                y >> 8
            );
        }
    }
}
