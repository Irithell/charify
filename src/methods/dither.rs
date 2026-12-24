//! DI: threshold and dithering, plus the TP methods that keep a GIF stable. All of them return braille dots.

use crate::{
    filters::*,
    prep::{Last, Memory, Scene},
};
use std::{
    collections::BTreeMap,
    sync::{Arc, LazyLock, Mutex, PoisonError},
};

pub type Dots = Vec<bool>;

/// Returns the size of the dot grid, 2×4 per cell.
fn size(s: &Scene) -> (usize, usize) {
    (s.cols * 2, s.rows * 4)
}

pub fn threshold(a: &[f32], t: f64) -> Dots {
    a.iter().map(|&v| v as f64 > t).collect()
}

/// Lights a dot when `keep(brightness, x, y)` says so.
fn dots_by(a: &[f32], w: usize, keep: impl Fn(f64, usize, usize) -> bool) -> Dots {
    a.iter()
        .enumerate()
        .map(|(i, &v)| keep(v as f64, i % w, i / w))
        .collect()
}

/// Returns a cut measured on the first frame and kept for the whole GIF.
fn kept_cut(m: &mut Memory, find: impl FnOnce() -> f64) -> f64 {
    m.cuts.get_or_insert_with(|| vec![find()])[0]
}

pub fn fixed(s: &Scene, _: &mut Memory) -> Dots {
    threshold(&s.tone(2, 4), s.cut)
}

pub fn otsu_cut(a: &[f32], m: &mut Memory) -> f64 {
    kept_cut(m, || {
        let mut hist = [0.0f64; 256];
        for &v in a {
            hist[round(clamp01(v as f64) * 255.0) as usize] += 1.0;
        }
        let total = a.len() as f64;
        let sum: f64 = hist.iter().enumerate().map(|(i, n)| i as f64 * n).sum();
        let (mut below, mut count, mut best) = (0.0, 0.0, -1.0);
        let (mut low, mut high) = (127, 127);
        for (i, n) in hist.iter().enumerate() {
            count += n;
            if count == 0.0 {
                continue;
            }
            let rest = total - count;
            if rest == 0.0 {
                break;
            }
            below += i as f64 * n;
            let d = below / count - (sum - below) / rest;
            let v = count * rest * d * d;
            // a flat top is common in drawings: use its middle
            if v > best * 1.000001 {
                best = v;
                (low, high) = (i, i);
            } else if v >= best * 0.999999 {
                high = i;
            }
        }
        ((low + high) as f64 / 2.0 + 0.5) / 255.0
    })
}

pub fn otsu(s: &Scene, m: &mut Memory) -> Dots {
    let a = s.tone(2, 4);
    let cut = otsu_cut(&a, m) + s.num("offset");
    threshold(&a, cut)
}

/// Returns the brightness with the mean and the deviation around each dot.
fn with_stats(s: &Scene) -> (Map, Map, Map) {
    let (w, h) = size(s);
    let a = s.tone(2, 4);
    let (mean, dev) = local_stats(&a, w, h, (w as f64 / s.num("regions")).max(2.0));
    (a, mean, dev)
}

/// Compares each dot with a cut made from the mean and the deviation around it.
fn by_region((a, mean, dev): (Map, Map, Map), cut: impl Fn(f64, f64) -> f64) -> Dots {
    (0..a.len())
        .map(|i| a[i] as f64 > cut(mean[i] as f64, dev[i] as f64))
        .collect()
}

pub fn sauvola(s: &Scene, _: &mut Memory) -> Dots {
    let (k, bias) = (s.num("k"), s.num("bias"));
    by_region(with_stats(s), |m, d| {
        m * (1.0 + k * (d / 0.5 - 1.0)) + (s.cut - 0.5) * 0.6 + bias
    })
}

pub fn niblack(s: &Scene, _: &mut Memory) -> Dots {
    let k = s.num("k");
    by_region(with_stats(s), |m, d| m - k * d + (s.cut - 0.5) * 0.6)
}

pub fn wolf(s: &Scene, _: &mut Memory) -> Dots {
    let stats = with_stats(s);
    let low = percentile(&stats.0, 0.01);
    let top = percentile(&stats.2, 0.99).max(0.01);
    let k = s.num("k");
    by_region(stats, |m, d| {
        m - k * (1.0 - d / top) * (m - low) + (s.cut - 0.5) * 0.6
    })
}

pub fn bradley(s: &Scene, _: &mut Memory) -> Dots {
    let (w, h) = size(s);
    let a = s.tone(2, 4);
    let mean = box_mean(
        &a,
        w,
        h,
        (round(w as f64 / s.num("regions")) as usize).max(2),
    );
    let ratio = s.num("ratio");
    (0..a.len())
        .map(|i| a[i] as f64 > mean[i] as f64 * (ratio + (s.cut - 0.5)))
        .collect()
}

pub fn otsu_levels(s: &Scene, m: &mut Memory) -> Dots {
    const N: usize = 48;
    let a = s.tone(2, 4);
    let cuts = m.cuts.get_or_insert_with(|| {
        let (mut count, mut sum) = ([0.0f64; N + 1], [0.0f64; N + 1]);
        for &v in &a {
            count[((v as f64 * N as f64) as usize).min(N - 1) + 1] += 1.0;
        }
        for i in 1..=N {
            sum[i] = sum[i - 1] + count[i] * i as f64;
            count[i] += count[i - 1];
        }
        let part = |x: usize, y: usize| {
            let p = count[y] - count[x];
            if p > 0.0 {
                (sum[y] - sum[x]).powi(2) / p
            } else {
                0.0
            }
        };
        let (mut best, mut pick) = (-1.0, [12, 24, 36]);
        for i in 1..N - 2 {
            for j in i + 1..N - 1 {
                for k in j + 1..N {
                    let v = part(0, i) + part(i, j) + part(j, k) + part(k, N);
                    if v > best {
                        (best, pick) = (v, [i, j, k]);
                    }
                }
            }
        }
        pick.map(|i| i as f64 / N as f64).to_vec()
    });
    let offset = s.num("offset");
    dots_by(&a, s.cols * 2, |v, x, y| {
        let level = cuts.iter().filter(|&&t| v >= t + offset).count() as f64 / 3.0;
        [0.125, 0.625, 0.875, 0.375][(y & 1) * 2 + (x & 1)] < level
    })
}

pub fn kittler(s: &Scene, m: &mut Memory) -> Dots {
    const N: usize = 128;
    let a = s.tone(2, 4);
    let cut = kept_cut(m, || {
        let mut hist = [0.0f64; N];
        for &v in &a {
            hist[((v as f64 * N as f64) as usize).min(N - 1)] += 1.0;
        }
        // share and deviation of one side of the histogram
        let side = |bins: std::ops::Range<usize>| {
            let p: f64 = hist[bins.clone()].iter().sum();
            let m = bins.clone().map(|i| hist[i] * i as f64).sum::<f64>() / p;
            let v: f64 = bins.map(|i| hist[i] * (i as f64 - m).powi(2)).sum();
            (p / a.len() as f64, (v / p).sqrt())
        };
        let (mut best, mut at) = (f64::INFINITY, 0.5);
        for t in 1..N {
            let ((p, s), (q, r)) = (side(0..t), side(t..N));
            if p <= 0.01 || q <= 0.01 {
                continue;
            }
            let e =
                2.0 * (p * (s + 0.5).ln() + q * (r + 0.5).ln()) - 2.0 * (p * p.ln() + q * q.ln());
            if e < best {
                (best, at) = (e, t as f64 / N as f64);
            }
        }
        at
    });
    threshold(&a, cut + s.num("offset"))
}

/// Neighbor and share of the error: x, y, weight.
pub type Kernel = [(i64, i64, f64)];

pub const FLOYD: &Kernel = &[
    (1, 0, 7.0 / 16.0),
    (-1, 1, 3.0 / 16.0),
    (0, 1, 5.0 / 16.0),
    (1, 1, 1.0 / 16.0),
];
const ATKINSON: &Kernel = &[
    (1, 0, 0.125),
    (2, 0, 0.125),
    (-1, 1, 0.125),
    (0, 1, 0.125),
    (1, 1, 0.125),
    (0, 2, 0.125),
];

/// A brightness map being drawn: `add` gives a share of the error to a neighbor, when it exists.
pub struct Errors {
    map: Map,
    w: i64,
    h: i64,
}

impl Errors {
    pub fn new(a: &[f32], w: usize, h: usize) -> Self {
        Self {
            map: a.to_vec(),
            w: w as i64,
            h: h as i64,
        }
    }

    pub fn at(&self, i: usize) -> f64 {
        self.map[i] as f64
    }

    pub fn add(&mut self, x: i64, y: i64, e: f64) {
        if x >= 0 && x < self.w && y < self.h {
            let v = &mut self.map[(y * self.w + x) as usize];
            *v = (*v as f64 + e) as f32;
        }
    }
}

/// Visits every dot row by row; with `snake`, odd rows go backwards. Gives index, x, y and direction.
pub fn walk(w: usize, h: usize, snake: bool, mut f: impl FnMut(usize, i64, i64, i64)) {
    for y in 0..h {
        let back = snake && y & 1 == 1;
        for q in 0..w {
            let x = if back { w - 1 - q } else { q };
            f(y * w + x, x as i64, y as i64, if back { -1 } else { 1 });
        }
    }
}

/// How a method spreads its error.
#[derive(Clone, Copy)]
pub struct Flow {
    pub cut: f64,
    pub strength: f64,
    pub snake: bool,
}

impl Flow {
    /// Reads the parameters of the method being used.
    pub fn of(s: &Scene) -> Self {
        Self {
            cut: s.cut,
            strength: s.num("strength"),
            snake: s.switch("serpentine"),
        }
    }
}

pub fn diffuse(a: &[f32], w: usize, h: usize, kernel: &Kernel, flow: Flow) -> Dots {
    let (mut g, mut out) = (Errors::new(a, w, h), vec![false; w * h]);
    walk(w, h, flow.snake, |i, x, y, dir| {
        out[i] = g.at(i) > flow.cut;
        let e = (g.at(i) - out[i] as u8 as f64) * flow.strength;
        for &(dx, dy, q) in kernel {
            g.add(x + dx * dir, y + dy, e * q);
        }
    });
    out
}

pub fn atkinson_dots(s: &Scene, x: usize, y: usize) -> Dots {
    diffuse(&s.tone(x, y), s.cols * x, s.rows * y, ATKINSON, Flow::of(s))
}

pub fn atkinson(s: &Scene, _: &mut Memory) -> Dots {
    atkinson_dots(s, 2, 4)
}

fn by_kernel(s: &Scene, kernel: &Kernel) -> Dots {
    let (w, h) = size(s);
    diffuse(&s.tone(2, 4), w, h, kernel, Flow::of(s))
}

pub fn floyd(s: &Scene, _: &mut Memory) -> Dots {
    by_kernel(s, FLOYD)
}

/// Diffuses with a kernel in its usual table form: the current dot is the middle of the first row.
fn spread(s: &Scene, div: f64, rows: &[&[u8]]) -> Dots {
    let mut kernel = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        for (i, &v) in row.iter().enumerate().filter(|c| *c.1 > 0) {
            let dx = i as i64 - (row.len() >> 1) as i64;
            kernel.push((dx, y as i64, v as f64 / div));
        }
    }
    by_kernel(s, &kernel)
}

pub fn jarvis(s: &Scene, _: &mut Memory) -> Dots {
    spread(
        s,
        48.0,
        &[&[0, 0, 0, 7, 5], &[3, 5, 7, 5, 3], &[1, 3, 5, 3, 1]],
    )
}
pub fn stucki(s: &Scene, _: &mut Memory) -> Dots {
    spread(
        s,
        42.0,
        &[&[0, 0, 0, 8, 4], &[2, 4, 8, 4, 2], &[1, 2, 4, 2, 1]],
    )
}
pub fn burkes(s: &Scene, _: &mut Memory) -> Dots {
    spread(s, 32.0, &[&[0, 0, 0, 8, 4], &[2, 4, 8, 4, 2]])
}
pub fn sierra(s: &Scene, _: &mut Memory) -> Dots {
    spread(
        s,
        32.0,
        &[&[0, 0, 0, 5, 3], &[2, 4, 5, 4, 2], &[0, 2, 3, 2, 0]],
    )
}
pub fn sierra_two(s: &Scene, _: &mut Memory) -> Dots {
    spread(s, 16.0, &[&[0, 0, 0, 4, 3], &[1, 2, 3, 2, 1]])
}
pub fn sierra_lite(s: &Scene, _: &mut Memory) -> Dots {
    spread(s, 4.0, &[&[0, 0, 2], &[1, 1, 0]])
}

pub fn atkinson_outline(s: &Scene, _: &mut Memory) -> Dots {
    let (w, h) = size(s);
    let soft = blur(&s.lum(4, 8), w * 2, h * 2, s.edge);
    let edges = half(&sobel(&soft, w * 2, h * 2).size, w * 2, h * 2);
    let top = percentile(&edges, 0.97).max(0.05);
    let (darkness, start) = (s.num("darkness"), s.num("start"));
    let a = map2(&s.tone(2, 4), &edges, |v, m| {
        v - clamp01(m / top - start) * darkness
    });
    diffuse(&a, w, h, ATKINSON, Flow::of(s))
}

/// Weights by tone: tone from 0 to 127, right, below left, below. Only key tones; the rest is interpolated.
const OSTROMOUKHOV: &[[f64; 4]] = &[
    [0., 13., 0., 5.],
    [2., 21., 0., 10.],
    [3., 7., 0., 4.],
    [10., 7., 3., 3.],
    [22., 3., 2., 1.],
    [32., 20., 10., 19.],
    [44., 177., 120., 95.],
    [64., 11., 10., 0.],
    [72., 5., 7., 1.],
    [77., 4., 1., 1.],
    [85., 35., 14., 11.],
    [95., 5., 3., 2.],
    [127., 4., 3., 1.],
];
const ZHOU_FANG: &[[f64; 4]] = &[
    [0., 13., 0., 5.],
    [1., 1300249., 0., 499250.],
    [2., 213113., 287., 99357.],
    [3., 351854., 0., 199965.],
    [4., 801100., 0., 490999.],
    [10., 704075., 297466., 303694.],
    [22., 46613., 31917., 21469.],
    [32., 47482., 30617., 21900.],
    [44., 43024., 42131., 14826.],
    [64., 36411., 43219., 20369.],
    [72., 38477., 53843., 7678.],
    [77., 40503., 51547., 7948.],
    [85., 35865., 34108., 30026.],
    [95., 34117., 36899., 28983.],
    [102., 35464., 35049., 29485.],
    [107., 16477., 18810., 14712.],
    [112., 33360., 37954., 28685.],
    [127., 35269., 36066., 28664.],
];
const ZHOU_FANG_NOISE: &[[f64; 2]] = &[
    [0., 0.],
    [44., 0.34],
    [64., 0.5],
    [85., 1.],
    [95., 0.17],
    [102., 0.5],
    [107., 0.7],
    [112., 0.79],
    [127., 1.],
];

/// Fills the 128 tones from the key ones. The first column is the tone.
fn by_tone<const N: usize>(table: &[[f64; N]]) -> Vec<[f64; N]> {
    (0..128)
        .map(|t| {
            let t = t as f64;
            let j = table.iter().position(|r| r[0] >= t).unwrap_or(1).max(1);
            let (a, b) = (table[j - 1], table[j]);
            let q = clamp01((t - a[0]) / (b[0] - a[0]));
            std::array::from_fn(|k| a[k] + (b[k] - a[k]) * q)
        })
        .collect()
}

/// `noise` has the table by tone, the strength, and the seed.
fn tone_diffuse(s: &Scene, table: &[[f64; 4]], noise: Option<(&[[f64; 2]], f64, u32)>) -> Dots {
    let (w, h) = size(s);
    let a = s.tone(2, 4);
    let shares: Vec<[f64; 4]> = table
        .iter()
        .map(|r| {
            let sum = r[1] + r[2] + r[3];
            [r[0], r[1] / sum, r[2] / sum, r[3] / sum]
        })
        .collect();
    let weights = by_tone(&shares);
    let mut noise = noise.map(|(table, amount, seed)| (by_tone(table), amount, Random(seed)));
    let flow = Flow::of(s);
    let (mut g, mut out) = (Errors::new(&a, w, h), vec![false; w * h]);
    walk(w, h, flow.snake, |i, x, y, dir| {
        let level = round(clamp01(a[i] as f64) * 255.0) as usize;
        let k = level.min(255 - level);
        let shake = noise.as_mut().map_or(0.0, |(table, amount, random)| {
            (random.next() - 0.5) * 0.5 * table[k][1] * *amount
        });
        out[i] = g.at(i) > flow.cut + shake;
        let e = (g.at(i) - out[i] as u8 as f64) * flow.strength;
        g.add(x + dir, y, e * weights[k][1]);
        g.add(x - dir, y + 1, e * weights[k][2]);
        g.add(x, y + 1, e * weights[k][3]);
    });
    out
}

pub fn ostromoukhov(s: &Scene, _: &mut Memory) -> Dots {
    tone_diffuse(s, OSTROMOUKHOV, None)
}

pub fn zhou_fang(s: &Scene, _: &mut Memory) -> Dots {
    tone_diffuse(
        s,
        ZHOU_FANG,
        Some((ZHOU_FANG_NOISE, s.num("noise"), s.whole("seed") as u32)),
    )
}

/// Spreads the error along a Hilbert curve.
pub fn riemersma(s: &Scene, _: &mut Memory) -> Dots {
    let (q, decay) = (s.whole("memory"), s.num("decay"));
    let (w, h) = size(s);
    let a = s.tone(2, 4);
    let n = w.max(h).next_power_of_two();
    let fade: Vec<f64> = (0..q)
        .map(|i| decay.powf(-(i as f64) / (q - 1) as f64))
        .collect();
    let total: f64 = fade.iter().sum();
    let (mut out, mut tail) = (vec![false; w * h], vec![0.0f32; q]);
    for d in 0..n * n {
        let (mut x, mut y, mut t, mut side) = (0, 0, d, 1);
        while side < n {
            let rx = (t / 2) & 1;
            let ry = (t ^ rx) & 1;
            if ry == 0 {
                if rx == 1 {
                    (x, y) = (side - 1 - x, side - 1 - y);
                }
                (x, y) = (y, x);
            }
            x += side * rx;
            y += side * ry;
            t /= 4;
            side *= 2;
        }
        if x >= w || y >= h {
            continue;
        }
        let i = y * w + x;
        let sum: f64 = tail.iter().zip(&fade).map(|(&e, f)| e as f64 * f).sum();
        let v = a[i] as f64 + sum / total * 4.0;
        out[i] = v > s.cut;
        tail.copy_within(..q - 1, 1);
        tail[0] = ((v - out[i] as u8 as f64) * 0.25) as f32;
    }
    out
}

const KNUTH: [u8; 64] = [
    34, 48, 40, 32, 29, 15, 23, 31, 42, 58, 56, 53, 21, 5, 7, 10, 50, 62, 61, 45, 13, 1, 2, 18, 38,
    46, 54, 37, 25, 17, 9, 26, 28, 14, 22, 30, 35, 49, 41, 33, 20, 4, 6, 11, 43, 59, 57, 52, 12, 0,
    3, 19, 51, 63, 60, 44, 24, 16, 8, 27, 39, 47, 55, 36,
];

/// Returns the neighbors up to `r` away, inside the map: index and distance in x and y.
fn around(i: usize, w: usize, h: usize, r: i64) -> impl Iterator<Item = (usize, i64, i64)> {
    let (x, y) = ((i % w) as i64, (i / w) as i64);
    (-r..=r)
        .flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy)))
        .filter_map(move |(dx, dy)| {
            let (px, py) = (x + dx, y + dy);
            let inside = px >= 0 && py >= 0 && px < w as i64 && py < h as i64;
            inside.then_some(((py * w as i64 + px) as usize, dx, dy))
        })
}

/// Shares the error between the neighbors in `to`, by weight.
fn share_error(g: &mut Map, e: f64, to: &[(usize, f64)]) {
    let sum: f64 = to.iter().map(|t| t.1).sum();
    for &(j, q) in to {
        g[j] = (g[j] as f64 + e * q / sum) as f32;
    }
}

pub fn dot_diffusion(s: &Scene, _: &mut Memory) -> Dots {
    let (w, h) = size(s);
    let (mut g, mut out) = (s.tone(2, 4), vec![false; w * h]);
    let class = |i: usize| KNUTH[((i / w) & 7) * 8 + ((i % w) & 7)];
    let mut order: Vec<usize> = (0..w * h).collect();
    order.sort_by_key(|&i| class(i));
    let strength = s.num("strength");
    let mut to = Vec::new();
    for i in order {
        out[i] = g[i] as f64 > s.cut;
        to.clear();
        to.extend(
            around(i, w, h, 1)
                .filter(|n| class(n.0) > class(i))
                .map(|(j, dx, dy)| (j, if dx != 0 && dy != 0 { 1.0 } else { 2.0 })),
        );
        let e = (g[i] as f64 - out[i] as u8 as f64) * strength;
        share_error(&mut g, e, &to);
    }
    out
}

/// Li and Mould: decides the surest dots first and pushes the error to neighbors that accept it.
pub fn contrast_aware(s: &Scene, _: &mut Memory) -> Dots {
    let (w, h) = size(s);
    let a = s.tone(2, 4);
    let (radius, noise) = (s.whole("radius") as i64, s.num("noise"));
    let rank: Map = (0..w * h)
        .map(|i| ((a[i] as f64 - 0.5).abs() + blue_at(i % w, i / w) * noise) as f32)
        .collect();
    let mut order: Vec<usize> = (0..w * h).collect();
    order.sort_by(|&x, &y| rank[y].total_cmp(&rank[x]));
    let (mut g, mut out, mut done) = (a.clone(), vec![false; w * h], vec![false; w * h]);
    let mut to = Vec::new();
    for i in order {
        out[i] = g[i] as f64 > s.cut;
        done[i] = true;
        let e = g[i] as f64 - out[i] as u8 as f64;
        to.clear();
        to.extend(around(i, w, h, radius).filter_map(|(j, dx, dy)| {
            let d = dx * dx + dy * dy;
            let room = if e > 0.0 {
                a[j] as f64 + 0.02
            } else {
                1.02 - a[j] as f64
            };
            (d <= radius * radius + 1 && !done[j]).then_some((j, room / d as f64))
        }));
        share_error(&mut g, e, &to);
    }
    out
}

/// Diffuses the error along the edges, not across them.
pub fn structure_aware(s: &Scene, _: &mut Memory) -> Dots {
    let (w, h) = size(s);
    let a = s.tone(2, 4);
    let (detail, follow) = (s.num("detail"), s.num("pull"));
    let edge = sobel(&blur(&a, w, h, 0.8), w, h);
    let soft = blur(&a, w, h, 1.6);
    let (mut g, mut out) = (Errors::new(&a, w, h), vec![false; w * h]);
    walk(w, h, true, |i, x, y, dir| {
        let size = edge.size[i] as f64;
        let (tx, ty) = (
            -edge.y[i] as f64 / (size + 1e-6),
            edge.x[i] as f64 / (size + 1e-6),
        );
        let pull = clamp01(size * follow);
        out[i] = g.at(i) > s.cut - (a[i] as f64 - soft[i] as f64) * detail;
        let e = g.at(i) - out[i] as u8 as f64;
        let shares = [0, 1, 2, 3].map(|k| {
            let (dx, dy, f) = FLOYD[k];
            let (dx, dy) = ((dx * dir) as f64, dy as f64);
            let along = (dx * tx + dy * ty).abs() / dx.hypot(dy);
            f * (1.0 - pull + pull * (0.1 + 2.0 * along * along))
        });
        let sum: f64 = shares.iter().sum();
        for (&(dx, dy, _), q) in FLOYD.iter().zip(shares) {
            g.add(x + dx * dir, y + dy, e * q / sum);
        }
    });
    out
}

pub fn edge_modulated(s: &Scene, _: &mut Memory) -> Dots {
    let amount = s.num("amount");
    let (w, h) = size(s);
    let a = s.tone(2, 4);
    let (mut g, mut out) = (Errors::new(&a, w, h), vec![false; w * h]);
    walk(w, h, true, |i, x, y, dir| {
        out[i] = g.at(i) > s.cut - amount * (a[i] as f64 - 0.5);
        let e = g.at(i) - out[i] as u8 as f64;
        for &(dx, dy, q) in FLOYD {
            g.add(x + dx * dir, y + dy, e * q);
        }
    });
    out
}

const CLUSTER: [u8; 16] = [12, 5, 6, 13, 4, 0, 1, 7, 11, 3, 2, 8, 15, 10, 9, 14];

/// Compares each dot with a pattern of values from 0 to 1. With less `spread`, all of them come closer to the middle.
fn by_pattern(s: &Scene, a: &[f32], pattern: impl Fn(usize, usize) -> f64) -> Dots {
    let spread = s.num("spread");
    dots_by(a, s.cols * 2, |v, x, y| {
        v + s.cut - 0.5 > pattern(x, y) * spread + 0.5 * (1.0 - spread)
    })
}

/// Uses a square table that repeats.
fn ordered(s: &Scene, table: &[u8], side: usize) -> Dots {
    by_pattern(s, &s.tone(2, 4), |x, y| {
        (table[y % side * side + x % side] as f64 + 0.5) / table.len() as f64
    })
}

pub fn bayer(s: &Scene, _: &mut Memory) -> Dots {
    let size = s.whole("size");
    let (mut table, mut side) = (vec![0u8], 1);
    while side < size {
        // each quarter repeats the smaller table, in this order
        let quarter = |x: usize, y: usize| [0, 2, 3, 1][y / side * 2 + x / side];
        let at = |i: usize| {
            let (x, y) = (i % (side * 2), i / (side * 2));
            table[y % side * side + x % side] * 4 + quarter(x, y)
        };
        table = (0..side * side * 4).map(at).collect();
        side *= 2;
    }
    ordered(s, &table, side)
}

pub fn clustered(s: &Scene, _: &mut Memory) -> Dots {
    ordered(s, &CLUSTER, 4)
}

pub fn gradient_noise(s: &Scene, _: &mut Memory) -> Dots {
    by_pattern(s, &s.tone(2, 4), |x, y| {
        let turn = (0.06711056 * x as f64 + 0.00583715 * y as f64) % 1.0;
        52.9829189 * turn % 1.0
    })
}

/// Builds blue noise by putting one point at a time in the largest gap. More than one layer also spreads it in time.
fn blue_noise(size: usize, layers: usize) -> Vec<f64> {
    let n = size * size * layers;
    let mut random = Random(11);
    let mut energy: Map = (0..n).map(|_| (random.next() * 1e-3) as f32).collect();
    let (mut rank, mut used) = (vec![0.0; n], vec![false; n]);
    let mut near = Vec::new();
    for y in 0..13 {
        for x in 0..13 {
            let (dx, dy) = (x as f64 - 6.0, y as f64 - 6.0);
            let q = (-(dx * dx + dy * dy) / 4.5).exp();
            near.push(((x + size - 6) % size, (y + size - 6) % size, 0, q));
        }
    }
    for t in 1..layers {
        let d = t.min(layers - t) as f64;
        near.push((0, 0, t, (-d * d / 4.5).exp()));
    }
    for r in 0..n {
        let (mut best, mut at) = (f32::INFINITY, 0);
        for i in 0..n {
            if !used[i] && energy[i] < best {
                (best, at) = (energy[i], i);
            }
        }
        used[at] = true;
        rank[at] = (r as f64 + 0.5) / n as f64;
        let (t, y, x) = (at / (size * size), at / size % size, at % size);
        for &(dx, dy, dt, q) in &near {
            let layer = (t + dt) % layers * size * size;
            let e = &mut energy[layer + (y + dy) % size * size + (x + dx) % size];
            *e = (*e as f64 + q) as f32;
        }
    }
    rank
}

/// Returns the noise of a size, which is built only once.
fn blue_mask(size: usize, layers: usize) -> Arc<Vec<f64>> {
    type Masks = BTreeMap<(usize, usize), Arc<Vec<f64>>>;
    static MASKS: Mutex<Masks> = Mutex::new(BTreeMap::new());
    let mut masks = MASKS.lock().unwrap_or_else(PoisonError::into_inner);
    let mask = masks.entry((size, layers));
    mask.or_insert_with(|| Arc::new(blue_noise(size, layers)))
        .clone()
}

fn blue_at(x: usize, y: usize) -> f64 {
    static MASK: LazyLock<Arc<Vec<f64>>> = LazyLock::new(|| blue_mask(32, 1));
    MASK[(y & 31) * 32 + (x & 31)]
}

pub fn blue(s: &Scene, _: &mut Memory) -> Dots {
    let size = s.whole("size");
    let mask = blue_mask(size, 1);
    by_pattern(s, &s.tone(2, 4), |x, y| mask[y % size * size + x % size])
}

/// BL10: gives each tone always the same dots.
pub fn density(s: &Scene, _: &mut Memory) -> Dots {
    const FILL: [(usize, usize); 8] = [
        (0, 1),
        (1, 2),
        (1, 0),
        (0, 3),
        (1, 1),
        (0, 2),
        (0, 0),
        (1, 3),
    ];
    let a = s.tone(1, 1);
    dots_by(&vec![0.0; a.len() * 8], s.cols * 2, |_, x, y| {
        let lit = round(a[y / 4 * s.cols + x / 2] as f64 * 8.0) as usize;
        FILL[..lit].contains(&(x % 2, y % 4))
    })
}

/// Changes a dot only when it passes a margin.
pub fn hysteresis(s: &Scene, m: &mut Memory) -> Dots {
    let a = s.tone(2, 4);
    let margin = s.num("margin");
    let last = m.last.take().unwrap_or_default().dots;
    let dots: Dots = (0..a.len())
        .map(|i| {
            let hold = last
                .get(i)
                .map_or(0.0, |&on| if on { -margin } else { margin });
            a[i] as f64 > s.cut + hold
        })
        .collect();
    m.last = Some(Last {
        dots: dots.clone(),
        ..Last::default()
    });
    dots
}

/// Uses blue noise that changes at each frame in a way the eye blends.
pub fn blue_in_time(s: &Scene, m: &mut Memory) -> Dots {
    let layers = s.whole("layers");
    let mask = blue_mask(16, layers);
    let layer = (m.seen - 1) % layers * 256;
    by_pattern(s, &s.tone(2, 4), |x, y| {
        mask[layer + (y & 15) * 16 + (x & 15)]
    })
}

/// Pulls each dot to its previous state where the image did not change.
pub fn atkinson_memory(s: &Scene, m: &mut Memory) -> Dots {
    let (w, h) = size(s);
    let tone = s.tone(2, 4);
    let last = m.last.take();
    let [strength, weight, sensitivity] = ["strength", "weight", "sensitivity"].map(|n| s.num(n));
    let (mut g, mut dots) = (Errors::new(&tone, w, h), vec![false; w * h]);
    walk(w, h, false, |i, x, y, _| {
        let pull = last.as_ref().map_or(0.0, |l| {
            let still = 1.0 - clamp01((tone[i] as f64 - l.tone[i] as f64).abs() * sensitivity);
            still * weight * if l.dots[i] { -1.0 } else { 1.0 }
        });
        dots[i] = g.at(i) > s.cut + pull;
        let e = (g.at(i) - dots[i] as u8 as f64) * strength;
        for &(dx, dy, q) in ATKINSON {
            g.add(x + dx, y + dy, e * q);
        }
    });
    m.last = Some(Last {
        tone,
        dots: dots.clone(),
        ..Last::default()
    });
    dots
}

/// Measures where each block moved and takes the texture along.
pub fn motion(s: &Scene, m: &mut Memory) -> Dots {
    let (b, search, hold) = (s.whole("block"), s.whole("search") as i64, s.num("hold"));
    let (w, h) = size(s);
    let tone = s.tone(2, 4);
    let (bw, bh) = (w.div_ceil(b), h.div_ceil(b));
    let moved = |last: &Last, k: usize| {
        let (x0, y0) = (k % bw * b, k / bw * b);
        let cost = |dx: i64, dy: i64| {
            let mut sum = (dx.abs() + dy.abs()) as f64 * 0.02;
            for y in y0..h.min(y0 + b) {
                let from_y = (y as i64 - dy).clamp(0, h as i64 - 1) as usize * w;
                for x in x0..w.min(x0 + b) {
                    let from = from_y + (x as i64 - dx).clamp(0, w as i64 - 1) as usize;
                    sum += (tone[y * w + x] as f64 - last.tone[from] as f64).abs();
                }
            }
            sum
        };
        let (mut best, mut step) = (cost(0, 0) - hold, [0, 0]);
        for dy in -search..=search {
            for dx in -search..=search {
                let e = cost(dx, dy);
                if e < best {
                    (best, step) = (e, [dx, dy]);
                }
            }
        }
        let block = |at: usize, step: i64, n: usize| {
            ((at as i64 - step + b as i64 / 2) / b as i64).clamp(0, n as i64 - 1) as usize
        };
        let from = last.shift[block(y0, step[1], bh) * bw + block(x0, step[0], bw)];
        [from[0] + step[0], from[1] + step[1]]
    };
    let shift: Vec<[i64; 2]> = match m.last.take() {
        Some(last) => (0..bw * bh).map(|k| moved(&last, k)).collect(),
        None => vec![[0, 0]; bw * bh],
    };
    let dots = by_pattern(s, &tone, |x, y| {
        let [dx, dy] = shift[y / b * bw + x / b];
        let at = |p: usize, d: i64| (p as i64 - d).rem_euclid(32) as usize;
        blue_at(at(x, dx), at(y, dy))
    });
    m.last = Some(Last {
        tone,
        shift,
        ..Last::default()
    });
    dots
}
