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
        let px =
            |x: i32, y: i32| ROLE[t[(y.clamp(0, 7) * 8 + x.clamp(0, 7)) as usize] as usize][ch];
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

pub fn dist(a: &[f32], b: &[f32]) -> f32 {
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
const VERSION: u32 = 4;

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

// ---------------------------------------------------------------- groups of tiles that share banks

const LOOK: usize = 192;
type Seen = [f32; LOOK];
const NONE: Seen = [0.0; LOOK];

/// Like `features`, but by role, and slightly sharper: for pictures with outlines
fn seen(t: &Tile) -> Seen {
    let mut f = NONE;
    for i in 0..64i32 {
        for (dx, dy, w) in
            [(0, 0, 0.5), (1, 0, 0.125), (-1, 0, 0.125), (0, 1, 0.125), (0, -1, 0.125)]
        {
            let (x, y) = ((i % 8 + dx).clamp(0, 7), (i / 8 + dy).clamp(0, 7));
            let role = t[(y * 8 + x) as usize] as usize;
            if role > 0 {
                f[(role - 1) * 64 + i as usize] += w;
            }
        }
    }
    // White against dark is what the eye sees first.
    for i in 0..64 {
        f[i] *= 0.8;
        f[128 + i] *= 1.25;
    }
    f
}

fn apart(a: &Seen, b: &Seen) -> f32 {
    let mut sum = [0.0f32; 16];
    for (x, y) in a.chunks_exact(16).zip(b.chunks_exact(16)) {
        for i in 0..16 {
            sum[i] += (x[i] - y[i]) * (x[i] - y[i]);
        }
    }
    sum.iter().sum()
}

fn nearest_seen(f: &Seen, list: &[Seen]) -> (usize, f32) {
    let mut best = (0, f32::MAX);
    for (i, o) in list.iter().enumerate() {
        let d = apart(f, o);
        if d < best.1 {
            best = (i, d);
        }
    }
    best
}

/// Weighted middles of what belongs to each of `k`
fn middles<'a>(items: impl Iterator<Item = (&'a Seen, usize, f32)>, k: usize) -> Vec<(Seen, f32)> {
    let mut sum = vec![(NONE, 0.0f32); k];
    for (f, to, w) in items {
        sum[to].0.iter_mut().zip(f).for_each(|(s, v)| *s += v * w);
        sum[to].1 += w;
    }
    for (s, w) in sum.iter_mut().filter(|s| s.1 > 0.0) {
        s.iter_mut().for_each(|v| *v /= *w);
    }
    sum
}

/// 256 real tiles that stand in for a bank's
fn book(pool: HashMap<Tile, f32>) -> (Vec<Tile>, Vec<Seen>) {
    const K: usize = 256;
    let mut all: Vec<(Tile, f32)> = pool.into_iter().collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all.truncate(60_000);
    let f: Vec<Seen> = all.par_iter().map(|t| seen(&t.0)).collect();
    // To begin with, the most used ones and some from everywhere
    let mut mid: Vec<Seen> = (0..K.min(f.len()))
        .map(|i| f[if i < K / 4 { i } else { i * f.len() / K.max(f.len().min(K)) }])
        .collect();
    let mut index = Vec::new();
    for _ in 0..5 {
        index = f.par_iter().map(|x| nearest_seen(x, &mid).0).collect::<Vec<_>>();
        let new = middles(
            f.iter().zip(&index).zip(&all).map(|((f, i), t)| (f, *i, t.1.sqrt())),
            mid.len(),
        );
        for (m, (v, w)) in mid.iter_mut().zip(new) {
            if w > 0.0 {
                *m = v;
            }
        }
    }
    let mut real = vec![(f32::MAX, 0usize); mid.len()];
    for (i, &m) in index.iter().enumerate() {
        let d = apart(&f[i], &mid[m]);
        if d < real[m].0 {
            real[m] = (d, i);
        }
    }
    real.iter().filter(|r| r.0 < f32::MAX).map(|r| (all[r.1].0, f[r.1])).unzip()
}

type Banks = (Vec<u8>, Vec<Vec<u8>>, Vec<Vec<Tile>>, f32);

/// Shares groups of tiles out over banks of 256: each group's bank, its tiles' numbers there, the
/// banks, and the mean error
fn banks(groups: &[Vec<Tile>], weight: &[f32], n: usize) -> Banks {
    let mean: Vec<Seen> = groups
        .par_iter()
        .map(|g| {
            middles(
                g.iter()
                    .map(|t| (seen(t), 0, 1.0))
                    .collect::<Vec<_>>()
                    .iter()
                    .map(|t| (&t.0, t.1, t.2)),
                1,
            )[0]
            .0
        })
        .collect();
    let mut mid: Vec<Seen> = (0..n).map(|i| mean[i * mean.len() / n]).collect();
    let mut bank = Vec::new();
    for _ in 0..12 {
        bank = mean.par_iter().map(|x| nearest_seen(x, &mid).0).collect::<Vec<_>>();
        let new = middles(
            mean.iter().zip(&bank).zip(groups).map(|((m, b), g)| (m, *b, g.len() as f32)),
            n,
        );
        // An empty or tiny bank takes over a part of the fullest one.
        let full = (0..n).max_by(|&a, &b| new[a].1.total_cmp(&new[b].1)).unwrap();
        for b in 0..n {
            mid[b] = if new[b].1 * 12.0 < new[full].1 {
                let take = bank.iter().enumerate().filter(|x| *x.1 == full).nth(b * 37 % 200);
                mean[take.map_or(0, |t| t.0)]
            } else {
                new[b].0
            };
        }
    }
    let books = |bank: &[usize]| -> Vec<(Vec<Tile>, Vec<Seen>)> {
        (0..n)
            .into_par_iter()
            .map(|b| {
                let mut pool: HashMap<Tile, f32> = HashMap::new();
                for i in (0..groups.len()).filter(|i| bank[*i] == b) {
                    groups[i].iter().for_each(|t| *pool.entry(*t).or_default() += weight[i]);
                }
                book(pool)
            })
            .collect()
    };
    let mut made = books(&bank);
    for _ in 0..6 {
        bank = (0..groups.len())
            .into_par_iter()
            .map(|i| {
                let f: Vec<Seen> = groups[i].iter().map(seen).collect();
                // Only the few banks that look alike are worth a try.
                let mut near: Vec<usize> = (0..n).collect();
                near.sort_by(|&a, &b| {
                    apart(&mean[i], &mid[a]).total_cmp(&apart(&mean[i], &mid[b]))
                });
                near.truncate(5);
                near.push(bank[i]);
                let miss = |b: usize| f.iter().map(|f| nearest_seen(f, &made[b].1).1).sum::<f32>();
                near.into_iter().map(|b| (miss(b), b)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1
            })
            .collect();
        made = books(&bank);
    }
    let found: Vec<Vec<(usize, f32)>> = groups
        .par_iter()
        .zip(&bank)
        .map(|(g, &b)| g.iter().map(|t| nearest_seen(&seen(t), &made[b].1)).collect())
        .collect();
    let total: f32 =
        found.iter().zip(weight).map(|(f, w)| f.iter().map(|x| x.1 * w).sum::<f32>()).sum();
    let all: f32 = found.iter().zip(weight).map(|(f, w)| f.len() as f32 * w).sum();
    (
        bank.iter().map(|b| *b as u8).collect(),
        found.iter().map(|f| f.iter().map(|x| x.0 as u8).collect()).collect(),
        made.into_iter().map(|m| m.0).collect(),
        total / all,
    )
}

/// `banks`, kept on disk
pub fn banks_cached(groups: &[Vec<Tile>], weight: &[f32], n: usize) -> Banks {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (n, VERSION, "banks").hash(&mut h);
    groups.hash(&mut h);
    weight.iter().for_each(|w| w.to_bits().hash(&mut h));
    let path = std::path::PathBuf::from(CACHE).join(format!("{:016x}", h.finish()));
    let count: usize = groups.iter().map(|g| g.len()).sum();
    if let Some(d) = std::fs::read(&path).ok().filter(|d| d.len() > 4 + groups.len() + count) {
        let error = f32::from_le_bytes(d[..4].try_into().unwrap());
        let (bank, rest) = d[4..].split_at(groups.len());
        let (index, tiles) = rest.split_at(count);
        let mut index = index.iter().copied();
        let index = groups.iter().map(|g| index.by_ref().take(g.len()).collect()).collect();
        let tiles: Vec<Tile> = tiles.chunks_exact(64).map(|t| t.try_into().unwrap()).collect();
        return (bank.to_vec(), index, tiles.chunks(256).map(|b| b.to_vec()).collect(), error);
    }
    let mut made = banks(groups, weight, n);
    made.2.iter_mut().for_each(|b| b.resize(256, [0; 64]));
    let mut all = made.3.to_le_bytes().to_vec();
    all.extend(&made.0);
    all.extend(made.1.iter().flatten());
    all.extend(made.2.iter().flatten().flatten());
    let _ = std::fs::create_dir_all(CACHE);
    let _ = std::fs::write(path, all);
    made
}
