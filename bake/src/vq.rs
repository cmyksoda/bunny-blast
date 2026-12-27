//! Shrinks sets of ideal tiles to the few that fit a bank, by perceptual k-means.

use crate::paint::Tile;
use rayon::prelude::*;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// Brightness and colorfulness of each role, averaged over the four palettes.
const ROLE: [[f32; 2]; 4] = [[0.84, 0.35], [1.0, 0.0], [0.62, 0.95], [0.15, 0.6]];
const BLUR: [f32; 3] = [0.25, 0.5, 0.25];

/// What a tile looks like from a little distance
pub fn features(t: &Tile, out: &mut Vec<f32>) {
    for ch in 0..2 {
        let px = |x: i32, y: i32| {
            ROLE[t[(y.clamp(0, 7) * 8 + x.clamp(0, 7)) as usize] as usize][ch]
        };
        for y in 0..8 {
            for x in 0..8 {
                let mut sum = 0.0;
                for (j, wy) in BLUR.iter().enumerate() {
                    for (i, wx) in BLUR.iter().enumerate() {
                        sum += wx * wy * px(x + i as i32 - 1, y + j as i32 - 1);
                    }
                }
                out.push(sum);
            }
        }
    }
}

fn dist(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

/// Splits items into at most `k` groups. Gives each item's group, the item nearest to each group's
/// middle, and the mean error.
pub fn group(items: &[Vec<f32>], weight: &[f32], k: usize) -> (Vec<usize>, Vec<usize>, f32) {
    let nearest = |x: &[f32], centers: &[Vec<f32>]| {
        let mut best = (0, f32::MAX);
        for (i, c) in centers.iter().enumerate() {
            let d = dist(x, c);
            if d < best.1 {
                best = (i, d);
            }
        }
        best
    };
    // k-means++ seeding with a fixed generator, so builds are repeatable.
    let mut rng = 0x1234_5678_9abc_def1u64;
    let mut rand = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng >> 40) as f32 / (1u64 << 24) as f32
    };
    let first = (0..weight.len()).max_by(|&a, &b| weight[a].total_cmp(&weight[b])).unwrap();
    let mut centers = vec![items[first].clone()];
    let mut near: Vec<f32> = items.par_iter().map(|x| dist(x, &centers[0])).collect();
    while centers.len() < k.min(items.len()) {
        let total: f64 = near.iter().zip(weight).map(|(d, w)| (d * w) as f64).sum();
        let mut target = rand() as f64 * total;
        let mut pick = near.len() - 1;
        for i in 0..near.len() {
            target -= (near[i] * weight[i]) as f64;
            if target <= 0.0 {
                pick = i;
                break;
            }
        }
        let c = items[pick].clone();
        near.par_iter_mut().zip(items).for_each(|(n, x)| *n = n.min(dist(x, &c)));
        centers.push(c);
    }
    let mut assign: Vec<(usize, f32)> = Vec::new();
    for _ in 0..12 {
        assign = items.par_iter().map(|x| nearest(x, &centers)).collect();
        let mut members = vec![Vec::new(); centers.len()];
        for (i, a) in assign.iter().enumerate() {
            members[a.0].push(i);
        }
        centers = members
            .par_iter()
            .zip(&centers)
            .map(|(list, old)| {
                let total: f32 = list.iter().map(|&i| weight[i]).sum();
                if total <= 0.0 {
                    return old.clone();
                }
                let mut sum = vec![0f32; old.len()];
                for &i in list {
                    sum.iter_mut().zip(&items[i]).for_each(|(s, v)| *s += v * weight[i]);
                }
                sum.iter().map(|s| s / total).collect()
            })
            .collect();
    }
    // Use the real item closest to each middle: averages would look blurry.
    let mut middle = vec![(usize::MAX, f32::MAX); centers.len()];
    for (i, a) in assign.iter().enumerate() {
        if a.1 < middle[a.0].1 {
            middle[a.0] = (i, a.1);
        }
    }
    let chosen: Vec<usize> = middle.iter().filter(|m| m.0 != usize::MAX).map(|m| m.0).collect();
    let real: Vec<Vec<f32>> = chosen.iter().map(|&i| items[i].clone()).collect();
    let last: Vec<(usize, f32)> = items.par_iter().map(|x| nearest(x, &real)).collect();
    let error = last.iter().zip(weight).map(|(a, w)| a.1 * w).sum::<f32>()
        / weight.iter().sum::<f32>().max(1e-9);
    (last.iter().map(|a| a.0).collect(), chosen, error)
}

const CACHE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../project-data/tile-cache");
/// Bump when the grouping itself changes.
const VERSION: u32 = 2;

/// `group`, with results kept on disk: it is slow and depends only on its input.
pub fn group_cached(items: &[Vec<f32>], weight: &[f32], k: usize) -> (Vec<usize>, Vec<usize>, f32) {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (k, VERSION, items.len()).hash(&mut h);
    items.iter().flatten().chain(weight).for_each(|v| v.to_bits().hash(&mut h));
    let path = std::path::PathBuf::from(CACHE).join(format!("{:016x}", h.finish()));
    let words = |d: Vec<u8>| -> Vec<u32> {
        d.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect()
    };
    if let Some(d) = std::fs::read(&path).ok().map(words).filter(|d| d.len() > items.len() + 1) {
        let (groups, chosen) = d[1..].split_at(items.len());
        let list = |v: &[u32]| v.iter().map(|&i| i as usize).collect();
        return (list(groups), list(chosen), f32::from_bits(d[0]));
    }
    let r = group(items, weight, k);
    let all = [r.2.to_bits()].into_iter().chain(r.0.iter().chain(&r.1).map(|&i| i as u32));
    let _ = std::fs::create_dir_all(CACHE);
    let _ = std::fs::write(path, all.flat_map(u32::to_le_bytes).collect::<Vec<u8>>());
    r
}

/// The `k` tiles that stand in best for all of `items`, and which one each item gets
pub fn codebook(items: &[Tile], weight: &[f32], k: usize) -> (Vec<Tile>, Vec<u8>, f32) {
    let mut unique: Vec<Tile> = Vec::new();
    let mut total: Vec<f32> = Vec::new();
    let mut seen: HashMap<Tile, usize> = HashMap::new();
    let slot: Vec<usize> = items
        .iter()
        .zip(weight)
        .map(|(t, w)| {
            let i = *seen.entry(*t).or_insert_with(|| {
                unique.push(*t);
                total.push(0.0);
                unique.len() - 1
            });
            total[i] += w;
            i
        })
        .collect();
    if unique.len() <= k {
        return (unique, slot.iter().map(|&s| s as u8).collect(), 0.0);
    }
    let feats: Vec<Vec<f32>> = unique
        .par_iter()
        .map(|t| {
            let mut f = Vec::with_capacity(128);
            features(t, &mut f);
            f
        })
        .collect();
    // Frequent tiles count more, but not in proportion, so rare ones keep a seat.
    let w: Vec<f32> = total.iter().map(|w| (w + 0.02).powf(0.6)).collect();
    let (groups, chosen, error) = group_cached(&feats, &w, k);
    (
        chosen.iter().map(|&i| unique[i]).collect(),
        slot.iter().map(|&s| groups[s] as u8).collect(),
        error,
    )
}
