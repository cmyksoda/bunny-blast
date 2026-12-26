//! Shrinks a set of ideal tiles to a codebook of at most `k`, by perceptual k-means.

use crate::paint::Tile;
use rayon::prelude::*;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

const BLUR: [f32; 3] = [0.25, 0.5, 0.25];
const RAW_WEIGHT: f32 = 0.35;
/// Brightness and colorfulness of each role, averaged over the four palettes.
const ROLE: [[f32; 2]; 4] = [[0.84, 0.35], [1.0, 0.0], [0.62, 0.95], [0.15, 0.6]];

fn features(tile: &[u8]) -> Vec<f32> {
    let mut out = Vec::with_capacity(tile.len() * 4);
    for t in tile.chunks(64) {
        for ch in 0..2 {
            let px =
                |x: i32, y: i32| ROLE[t[(y.clamp(0, 7) * 8 + x.clamp(0, 7)) as usize] as usize][ch];
            for y in 0..8 {
                for x in 0..8 {
                    let mut acc = 0.0;
                    for (j, wy) in BLUR.iter().enumerate() {
                        for (i, wx) in BLUR.iter().enumerate() {
                            acc += wx * wy * px(x + i as i32 - 1, y + j as i32 - 1);
                        }
                    }
                    out.push(acc);
                    out.push(px(x, y) * RAW_WEIGHT);
                }
            }
        }
    }
    out
}

fn dist(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

fn nearest(f: &[f32], centers: &[Vec<f32>]) -> (usize, f32) {
    let mut best = (0, f32::MAX);
    for (i, c) in centers.iter().enumerate() {
        let d = dist(f, c);
        if d < best.1 {
            best = (i, d);
        }
    }
    best
}

pub struct Codebook {
    /// Chosen tiles; each entry may be several 8x8 tiles that share one number.
    pub tiles: Vec<Vec<u8>>,
    /// Codebook index for every input.
    pub index: Vec<u8>,
    pub mean_error: f32,
}

const CACHE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../project-data/tile-cache");
/// Bump when the clustering itself changes.
const VERSION: u32 = 1;

impl Codebook {
    fn encode(&self) -> Vec<u8> {
        let mut d = vec![self.tiles.len() as u8 - 1, (self.tiles[0].len() / 64) as u8];
        d.extend(self.mean_error.to_le_bytes());
        d.extend(self.tiles.iter().flatten());
        d.extend(&self.index);
        d
    }

    fn decode(d: &[u8]) -> Option<Codebook> {
        let (n, len) = (*d.first()? as usize + 1, *d.get(1)? as usize * 64);
        let tiles = d.get(6..6 + n * len)?.chunks(len).map(<[u8]>::to_vec).collect();
        Some(Codebook {
            tiles,
            index: d[6 + n * len..].to_vec(),
            mean_error: f32::from_le_bytes(d[2..6].try_into().ok()?),
        })
    }
}

/// Like `codebook`, but numbers 0.. go to `fixed` first and the rest of `k` is chosen freely.
pub fn codebook_after(fixed: &[Vec<u8>], items: &[Vec<u8>], k: usize) -> Codebook {
    let mut c = codebook(items, k - fixed.len());
    for i in &mut c.index {
        *i += fixed.len() as u8;
    }
    c.tiles.splice(0..0, fixed.iter().cloned());
    c
}

/// `items` are concatenated 64-byte tiles, all the same length.
pub fn codebook(items: &[Vec<u8>], k: usize) -> Codebook {
    // Clustering is slow and depends only on its input, so results are kept on disk.
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (items, k, VERSION).hash(&mut h);
    let path = std::path::PathBuf::from(CACHE).join(format!("{:016x}", h.finish()));
    if let Some(c) = std::fs::read(&path).ok().and_then(|d| Codebook::decode(&d)) {
        return c;
    }
    let c = cluster(items, k);
    let _ = std::fs::create_dir_all(CACHE);
    let _ = std::fs::write(path, c.encode());
    c
}

fn cluster(items: &[Vec<u8>], k: usize) -> Codebook {
    let mut unique: Vec<&Vec<u8>> = Vec::new();
    let mut weight: Vec<f32> = Vec::new();
    let mut seen: HashMap<&Vec<u8>, usize> = HashMap::new();
    let slot: Vec<usize> = items
        .iter()
        .map(|t| {
            let i = *seen.entry(t).or_insert_with(|| {
                unique.push(t);
                weight.push(0.0);
                unique.len() - 1
            });
            weight[i] += 1.0;
            i
        })
        .collect();
    if unique.len() <= k {
        return Codebook {
            tiles: unique.iter().map(|t| t.to_vec()).collect(),
            index: slot.iter().map(|&s| s as u8).collect(),
            mean_error: 0.0,
        };
    }
    let feats: Vec<Vec<f32>> = unique.par_iter().map(|t| features(t)).collect();
    // Frequent tiles count more, but not in proportion, so rare edges keep a seat.
    let w: Vec<f32> = weight.iter().map(|w| w.sqrt()).collect();

    // k-means++ seeding with a fixed generator, so builds are repeatable.
    let mut rng = 0x1234_5678_9abc_def1u64;
    let mut rand = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng >> 40) as f32 / (1u64 << 24) as f32
    };
    let first = (0..w.len()).max_by(|&a, &b| w[a].total_cmp(&w[b])).unwrap();
    let mut centers = vec![feats[first].clone()];
    let mut near: Vec<f32> = feats.par_iter().map(|f| dist(f, &centers[0])).collect();
    while centers.len() < k {
        let total: f32 = near.iter().zip(&w).map(|(d, w)| d * w).sum();
        let mut target = rand() * total;
        let mut pick = near.len() - 1;
        for i in 0..near.len() {
            target -= near[i] * w[i];
            if target <= 0.0 {
                pick = i;
                break;
            }
        }
        let c = feats[pick].clone();
        near.par_iter_mut().zip(&feats).for_each(|(n, f)| *n = n.min(dist(f, &c)));
        centers.push(c);
    }
    let mut assign: Vec<(usize, f32)> = Vec::new();
    for _ in 0..14 {
        assign = feats.par_iter().map(|f| nearest(f, &centers)).collect();
        let dim = feats[0].len();
        let mut sum = vec![vec![0.0f32; dim]; k];
        let mut tot = vec![0.0f32; k];
        for (i, &(c, _)) in assign.iter().enumerate() {
            tot[c] += w[i];
            for d in 0..dim {
                sum[c][d] += feats[i][d] * w[i];
            }
        }
        for c in 0..k {
            if tot[c] > 0.0 {
                centers[c] = sum[c].iter().map(|s| s / tot[c]).collect();
            }
        }
    }
    // Use the real tile closest to each center: averages would look blurry.
    let mut medoid = vec![(usize::MAX, f32::MAX); k];
    for (i, f) in feats.iter().enumerate() {
        let c = assign[i].0;
        let d = dist(f, &centers[c]);
        if d < medoid[c].1 {
            medoid[c] = (i, d);
        }
    }
    let chosen: Vec<usize> = medoid.iter().filter(|m| m.0 != usize::MAX).map(|m| m.0).collect();
    let cf: Vec<Vec<f32>> = chosen.iter().map(|&i| feats[i].clone()).collect();
    let fin: Vec<(usize, f32)> = feats.par_iter().map(|f| nearest(f, &cf)).collect();
    let err = fin.iter().zip(&w).map(|(a, w)| a.1 * w).sum::<f32>() / w.iter().sum::<f32>();
    Codebook {
        tiles: chosen.iter().map(|&i| unique[i].to_vec()).collect(),
        index: slot.iter().map(|&s| fin[s].0 as u8).collect(),
        mean_error: err,
    }
}

pub fn joined(tiles: &[Tile]) -> Vec<u8> {
    tiles.concat()
}
