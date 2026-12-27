//! NES colors and PNG output for previews.

/// 2C02 palette, RGB (the common "FCEUX/Mesen-like" set).
pub const RGB: [[u8; 3]; 64] = [
    [102, 102, 102],
    [0, 42, 136],
    [20, 18, 167],
    [59, 0, 164],
    [92, 0, 126],
    [110, 0, 64],
    [108, 6, 0],
    [86, 29, 0],
    [51, 53, 0],
    [11, 72, 0],
    [0, 82, 0],
    [0, 79, 8],
    [0, 64, 77],
    [0, 0, 0],
    [0, 0, 0],
    [0, 0, 0],
    [173, 173, 173],
    [21, 95, 217],
    [66, 64, 255],
    [117, 39, 254],
    [160, 26, 204],
    [183, 30, 123],
    [181, 49, 32],
    [153, 78, 0],
    [107, 109, 0],
    [56, 135, 0],
    [12, 147, 0],
    [0, 143, 50],
    [0, 124, 141],
    [0, 0, 0],
    [0, 0, 0],
    [0, 0, 0],
    [255, 254, 255],
    [100, 176, 255],
    [146, 144, 255],
    [198, 118, 255],
    [243, 106, 255],
    [254, 110, 204],
    [254, 129, 112],
    [234, 158, 34],
    [188, 190, 0],
    [136, 216, 0],
    [92, 228, 48],
    [69, 224, 130],
    [72, 205, 222],
    [79, 79, 79],
    [0, 0, 0],
    [0, 0, 0],
    [255, 254, 255],
    [192, 223, 255],
    [211, 210, 255],
    [232, 200, 255],
    [251, 194, 255],
    [254, 196, 234],
    [254, 204, 197],
    [247, 216, 165],
    [228, 229, 148],
    [207, 239, 150],
    [189, 244, 171],
    [179, 243, 204],
    [181, 235, 242],
    [184, 184, 184],
    [0, 0, 0],
    [0, 0, 0],
];

/// Universal background: the haze everything fades into.
pub const HAZE: u8 = 0x35;

/// Four background palettes; index 0 of each is `HAZE`.
pub const BG: [[u8; 4]; 4] = [
    [HAZE, 0x30, 0x25, 0x05], // strawberry
    [HAZE, 0x30, 0x3B, 0x1C], // mint
    [HAZE, 0x30, 0x33, 0x13], // lavender
    [HAZE, 0x30, 0x37, 0x17], // butter
];

/// Lines of the view kept back for the head bob. What comes after it on the screen sits this much
/// higher than in the tile map.
pub const HIDDEN: usize = 4;
/// The striped cloth under the status bar: first line on the screen and color of each stripe. Rendering
/// is off there while a picture goes up, so on those video frames it is the background color that
/// changes.
pub const CLOTH: [(usize, u8); 9] = [
    (206, 0x25),
    (212, 0x30),
    (214, 0x33),
    (220, 0x30),
    (222, 0x3B),
    (228, 0x30),
    (230, 0x37),
    (236, 0x30),
    (238, 0x25),
];

/// Sprite palettes; index 0 is transparent.
pub const SPRITES: [[u8; 4]; 4] = [
    [HAZE, 0x30, 0x23, 0x03], // imps
    [HAZE, 0x30, 0x25, 0x05], // hearts and the wand
    [HAZE, 0x30, 0x2B, 0x0C], // minty imps
    [HAZE, 0x30, 0x28, 0x17], // stars
];

/// Title palettes: BUNNY, green hill, purple hill, BLAST.
pub const TITLE: [[u8; 4]; 4] = [
    [HAZE, 0x30, 0x25, 0x05],
    [HAZE, 0x30, 0x3B, 0x1C],
    [HAZE, 0x30, 0x33, 0x13],
    [HAZE, 0x30, 0x23, 0x03],
];

/// `px` has three bytes a pixel, or four if parts are see-through.
pub fn write_png(path: &str, w: usize, h: usize, px: &[u8]) {
    let file = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(if px.len() == w * h * 4 { png::ColorType::Rgba } else { png::ColorType::Rgb });
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(px).unwrap();
}
