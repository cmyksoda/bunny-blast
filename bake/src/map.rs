//! Level data: sectors and the cell grid.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallMat { pub pat: u8, pub pal: u8 }

#[derive(Clone, Copy, Debug)]
pub struct Sector {
    pub floor: i32,
    pub ceil: i32,
    pub floor_mat: WallMat,
    pub ceil_mat: WallMat,
    /// Shown on steps up into this sector and drops down from its ceiling.
    pub riser: WallMat,
    pub solid: bool,
}

pub struct Map { pub w: usize, pub h: usize, pub cells: Vec<u8>, pub sectors: Vec<Sector> }

pub const STRIPES: u8 = 0;
pub const HEARTS: u8 = 1;
pub const BLOCKS: u8 = 2;
pub const GINGHAM: u8 = 3;

pub const STRAWB: u8 = 0;
pub const MINT: u8 = 1;
pub const LAV: u8 = 2;
pub const BUTTER: u8 = 3;

const fn m(pat: u8, pal: u8) -> WallMat { WallMat { pat, pal } }

fn open(floor: i32, ceil: i32, f: WallMat, c: WallMat, r: WallMat) -> Sector {
    Sector { floor, ceil, floor_mat: f, ceil_mat: c, riser: r, solid: false }
}

fn solid(w: WallMat) -> Sector {
    Sector { floor: 0, ceil: 0, floor_mat: w, ceil_mat: w, riser: w, solid: true }
}

impl Map {
    pub fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return b'H'; }
        self.cells[y as usize * self.w + x as usize]
    }

    pub fn sector(&self, id: u8) -> &Sector { &self.sectors[id as usize] }

    /// Test map: every feature in one place.
    pub fn demo() -> Map {
        let rows = [
            "HHHHHHHHHHHHHHHHHHHHHHHH",
            "H......HSSSSSSSSSSSSSSSH",
            "H......HccccccccccccccSH",
            "H..bb..HccccccccccccccSH",
            "H..bb..HccmmmmmmmmmcccSH",
            "H......HccmmmmmmmmmcccSH",
            "H......Bcc12mmmmmmm33cSH",
            "H.......ee12mmmmmmm33cSH",
            "H.......ee12mmmmmmm33cSH",
            "H......BccmmmmmmmmmcccSH",
            "HHH..HHHccmmmmmmmmmcccSH",
            "GGG..GGGccccccccccccccSH",
            "G......GccccccccccccccSH",
            "G.pp.p.GSSSSS....SSSSSSH",
            "G......GHHHHH....HHHHHHH",
            "G......BBBBBB....BBBBBBH",
            "G......................H",
            "G.pp.p.................H",
            "G......BBBBBBBBBBBBBBBBH",
            "GGGGGGGGHHHHHHHHHHHHHHHH",
        ];
        let mut sectors = vec![solid(m(BLOCKS, BUTTER)); 128];
        let mut set = |ch: u8, s: Sector| sectors[ch as usize] = s;
        set(b'H', solid(m(HEARTS, MINT)));
        set(b'S', solid(m(STRIPES, STRAWB)));
        set(b'B', solid(m(BLOCKS, BUTTER)));
        set(b'G', solid(m(GINGHAM, LAV)));
        let checks = m(0, STRAWB);
        let stars = m(0, LAV);
        set(b'.', open(32, 128, checks, stars, m(BLOCKS, BUTTER)));
        set(b'b', open(56, 128, m(0, MINT), stars, m(STRIPES, STRAWB)));
        set(b'c', open(32, 176, checks, stars, m(BLOCKS, BUTTER)));
        set(b'm', open(8, 176, m(0, MINT), stars, m(STRIPES, STRAWB)));
        set(b'1', open(24, 176, checks, stars, m(BLOCKS, BUTTER)));
        set(b'2', open(16, 176, checks, stars, m(BLOCKS, BUTTER)));
        set(b'3', open(40, 144, m(0, BUTTER), m(0, MINT), m(HEARTS, LAV)));
        set(b'e', open(32, 104, checks, m(0, BUTTER), m(HEARTS, STRAWB)));
        set(b'p', solid(m(STRIPES, MINT)));
        Map { w: 24, h: rows.len(), cells: rows.iter().flat_map(|r| r.bytes()).collect(), sectors }
    }
}
