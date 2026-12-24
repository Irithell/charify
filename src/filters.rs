//! Support math over brightness maps. Sums use 64 bits and maps store 32.

/// Brightness values in rows, from 0 to 1.
pub type Map = Vec<f32>;

pub fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// Rounds half up, also for negative numbers, as JavaScript does.
pub fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

pub fn map(a: &[f32], f: impl Fn(f64) -> f64) -> Map {
    a.iter().map(|&v| f(v as f64) as f32).collect()
}

pub fn map2(a: &[f32], b: &[f32], f: impl Fn(f64, f64) -> f64) -> Map {
    a.iter()
        .zip(b)
        .map(|(&p, &q)| f(p as f64, q as f64) as f32)
        .collect()
}

type Axis = Vec<Vec<(usize, f64)>>;

fn resample(src: &[f32], sw: usize, w: usize, xs: &Axis, ys: &Axis) -> Map {
    let mut tmp = Vec::with_capacity(src.len() / sw * w);
    for row in src.chunks_exact(sw) {
        tmp.extend(
            xs.iter()
                .map(|c| c.iter().map(|&(k, q)| row[k] as f64 * q).sum::<f64>() as f32),
        );
    }
    let mut out = Vec::with_capacity(ys.len() * w);
    let mut sums = vec![0.0f64; w];
    for c in ys {
        sums.fill(0.0);
        for &(k, q) in c {
            for (s, &v) in sums.iter_mut().zip(&tmp[k * w..(k + 1) * w]) {
                *s += v as f64 * q;
            }
        }
        out.extend(sums.iter().map(|&s| s as f32));
    }
    out
}

/// PR01: reduces by the mean of the area under each point.
pub fn resize(src: &[f32], sw: usize, sh: usize, w: usize, h: usize) -> Map {
    let axis = |n: usize, m: usize| -> Axis {
        (0..m)
            .map(|i| {
                let a = (i * n) as f64 / m as f64;
                let b = (((i + 1) * n) as f64 / m as f64).max(a + 1e-6);
                (a as usize..n.min(b.ceil() as usize))
                    .map(|k| {
                        let part = b.min(k as f64 + 1.0) - a.max(k as f64);
                        (k, part / (b - a))
                    })
                    .collect()
            })
            .collect()
    };
    resample(src, sw, w, &axis(sw, w), &axis(sh, h))
}

/// PR02 and PR03: reduces with a kernel that reaches `support` pixels.
pub fn resize_kernel(
    src: &[f32],
    [sw, sh, w, h]: [usize; 4],
    kernel: fn(f64) -> f64,
    support: f64,
) -> Map {
    let axis = |n: usize, m: usize| -> Axis {
        (0..m)
            .map(|i| {
                let s = (n as f64 / m as f64).max(1.0);
                let mid = (i as f64 + 0.5) * n as f64 / m as f64;
                let (from, to) = ((mid - support * s).floor(), mid + support * s);
                let taps: Vec<_> = (from as i64..=to.floor() as i64)
                    .map(|k| {
                        let at = k.clamp(0, n as i64 - 1) as usize;
                        (at, kernel((k as f64 + 0.5 - mid) / s))
                    })
                    .filter(|t| t.1 != 0.0)
                    .collect();
                let sum: f64 = taps.iter().map(|t| t.1).sum();
                taps.into_iter().map(|(k, q)| (k, q / sum)).collect()
            })
            .collect()
    };
    map(&resample(src, sw, w, &axis(sw, w), &axis(sh, h)), clamp01)
}

/// Reduces to half of each side.
pub fn half(a: &[f32], w: usize, h: usize) -> Map {
    resize(a, w, h, w / 2, h / 2)
}

/// Applies a gaussian blur that repeats the border.
pub fn blur(a: &[f32], w: usize, h: usize, sigma: f64) -> Map {
    let r = ((sigma * 2.5).ceil() as usize).max(1);
    // from the middle to the end; the other half is the same
    let kernel: Vec<f64> = (0..=r)
        .map(|i| (-((i * i) as f64) / (2.0 * sigma * sigma)).exp())
        .collect();
    let total = kernel[0] + 2.0 * kernel[1..].iter().sum::<f64>();
    let mut across = vec![0.0f32; w * h];
    by_rows(&mut across, w, r, |y, out| {
        let row = &a[y * w..(y + 1) * w];
        let mut line = vec![row[0]; w + 2 * r];
        line[r..r + w].copy_from_slice(row);
        line[r + w..].fill(row[w - 1]);
        weigh(out, &kernel, total, |i| (&line[r - i..], &line[r + i..]));
    });
    let mut out = vec![0.0f32; w * h];
    by_rows(&mut out, w, r, |y, out| {
        let row = |y: usize| &across[y * w..(y + 1) * w];
        weigh(out, &kernel, total, |i| {
            (row(y.saturating_sub(i)), row((y + i).min(h - 1)))
        });
    });
    out
}

/// Writes one row: for each step of the kernel, `pair` gives the values before and after each point.
fn weigh<'a>(
    out: &mut [f32],
    kernel: &[f64],
    total: f64,
    pair: impl Fn(usize) -> (&'a [f32], &'a [f32]),
) {
    let middle = pair(0).0;
    let mut sums: Vec<f64> = middle[..out.len()]
        .iter()
        .map(|&v| v as f64 * kernel[0])
        .collect();
    for (i, k) in kernel.iter().enumerate().skip(1) {
        let (before, after) = pair(i);
        for ((s, &p), &q) in sums.iter_mut().zip(before).zip(after) {
            *s += (p as f64 + q as f64) * k;
        }
    }
    for (o, s) in out.iter_mut().zip(sums) {
        *o = (s / total) as f32;
    }
}

/// Fills rows of `w` values. Large jobs, measured by the steps of each value, are split between the cores.
///
/// A part has at least 2 million steps, an estimate to make starting a thread worth it.
fn by_rows(out: &mut [f32], w: usize, steps: usize, f: impl Fn(usize, &mut [f32]) + Sync) {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let parts = (out.len() * steps / 2_000_000).clamp(1, cores);
    let rows = (out.len() / w).div_ceil(parts);
    let fill = |first: usize, part: &mut [f32]| {
        part.chunks_exact_mut(w)
            .enumerate()
            .for_each(|(i, row)| f(first + i, row));
    };
    if parts == 1 {
        return fill(0, out);
    }
    std::thread::scope(|s| {
        for (i, part) in out.chunks_mut(rows * w).enumerate() {
            let fill = &fill;
            s.spawn(move || fill(i * rows, part));
        }
    });
}

/// Returns `start` plus the squared differences. It stops early once the sum reaches `limit`.
pub fn squares(a: &[f32], b: &[f32], start: f64, limit: f64) -> f64 {
    let mut sum = start;
    for (a, b) in a.chunks(8).zip(b.chunks(8)) {
        if sum >= limit {
            break;
        }
        for (&p, &q) in a.iter().zip(b) {
            sum += (p as f64 - q as f64).powi(2);
        }
    }
    sum
}

/// Returns the mean and the standard deviation around each point.
pub fn local_stats(a: &[f32], w: usize, h: usize, sigma: f64) -> (Map, Map) {
    let mean = blur(a, w, h, sigma);
    let square = blur(&map(a, |v| v * v), w, h, sigma);
    let dev = map2(&square, &mean, |s, m| (s - m * m).max(0.0).sqrt());
    (mean, dev)
}

/// Returns the mean of a square window that reaches `r` points each way.
pub fn box_mean(a: &[f32], w: usize, h: usize, r: usize) -> Map {
    let mut sums = vec![0.0f64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut s = 0.0;
        for x in 0..w {
            s += a[y * w + x] as f64;
            sums[(y + 1) * (w + 1) + x + 1] = sums[y * (w + 1) + x + 1] + s;
        }
    }
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let (x0, x1) = (x.saturating_sub(r), w.min(x + r + 1));
            let (y0, y1) = (y.saturating_sub(r), h.min(y + r + 1));
            let at = |x: usize, y: usize| sums[y * (w + 1) + x];
            ((at(x1, y1) - at(x1, y0) - at(x0, y1) + at(x0, y0)) / ((x1 - x0) * (y1 - y0)) as f64)
                as f32
        })
        .collect()
}

pub fn percentile(a: &[f32], p: f64) -> f64 {
    let mut s = a.to_vec();
    let at = ((s.len() - 1) as f64 * p) as usize;
    *s.select_nth_unstable_by(at, f32::total_cmp).1 as f64
}

pub struct Gradient {
    pub size: Map,
    pub x: Map,
    pub y: Map,
}

pub fn sobel(a: &[f32], w: usize, h: usize) -> Gradient {
    let mut g = Gradient {
        size: vec![0.0; w * h],
        x: vec![0.0; w * h],
        y: vec![0.0; w * h],
    };
    for y in 0..h {
        let (up, down) = (y.saturating_sub(1) * w, (y + 1).min(h - 1) * w);
        for x in 0..w {
            let (l, r, row) = (x.saturating_sub(1), (x + 1).min(w - 1), y * w);
            let p = |i: usize| a[i] as f64;
            let gx = p(up + r) + 2.0 * p(row + r) + p(down + r)
                - p(up + l)
                - 2.0 * p(row + l)
                - p(down + l);
            let gy = p(down + l) + 2.0 * p(down + x) + p(down + r)
                - p(up + l)
                - 2.0 * p(up + x)
                - p(up + r);
            let i = row + x;
            (g.x[i], g.y[i]) = (gx as f32, gy as f32);
            g.size[i] = (g.x[i] as f64).hypot(g.y[i] as f64) as f32;
        }
    }
    g
}

/// Returns the direction of a gradient: 0 = horizontal, 1 = diagonal \, 2 = vertical, 3 = diagonal /.
pub fn sector(gx: f32, gy: f32) -> usize {
    let turn = (gy as f64).atan2(gx as f64) / (std::f64::consts::PI / 4.0);
    ((round(turn) as i32 + 4) % 4) as usize
}

pub type Color = [f64; 3];

/// Joins three channels into one list of colors.
pub fn triples(ch: &[Map; 3]) -> Vec<Color> {
    (0..ch[0].len())
        .map(|i| [ch[0][i] as f64, ch[1][i] as f64, ch[2][i] as f64])
        .collect()
}

pub fn distance2(a: &Color, b: &Color) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

pub fn nearest(p: &Color, list: &[Color]) -> usize {
    let (mut best, mut at) = (f64::INFINITY, 0);
    for (i, c) in list.iter().enumerate() {
        let d = distance2(p, c);
        if d < best {
            (best, at) = (d, i);
        }
    }
    at
}

pub fn mean_color<'a>(list: impl Iterator<Item = &'a Color>) -> Option<Color> {
    let (mut sum, mut n) = ([0.0; 3], 0.0);
    for c in list {
        (0..3).for_each(|i| sum[i] += c[i]);
        n += 1.0;
    }
    (n > 0.0).then(|| sum.map(|v| v / n))
}

/// Groups colors around `k` centers. It starts from spread points, so the result is always the same.
pub fn kmeans(points: &[Color], k: usize) -> (Vec<Color>, Vec<usize>) {
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|&a, &b| points[a][0].total_cmp(&points[b][0]));
    let mut centers: Vec<Color> = (0..k)
        .map(|i| points[order[((i as f64 + 0.5) * order.len() as f64 / k as f64) as usize]])
        .collect();
    let mut label = vec![0; points.len()];
    for _ in 0..8 {
        let mut sums = vec![[0.0; 4]; k];
        for (p, l) in points.iter().zip(&mut label) {
            *l = nearest(p, &centers);
            (0..3).for_each(|i| sums[*l][i] += p[i]);
            sums[*l][3] += 1.0;
        }
        for (c, s) in centers.iter_mut().zip(&sums) {
            if s[3] > 0.0 {
                *c = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
            }
        }
    }
    (centers, label)
}

pub fn linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub fn gamma(v: f64) -> f64 {
    if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Converts to OKLab, where distance follows the eye more closely.
pub fn oklab(c: &Color) -> Color {
    let [r, g, b] = c.map(linear);
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ]
}

/// Repeatable random numbers from 0 to 1 (mulberry32), so the same image always gives the same result.
pub struct Random(pub u32);

impl Random {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_average_keeps_the_mean() {
        let src: Map = (0..35).map(|i| i as f32 / 34.0).collect();
        for (w, h) in [(3, 2), (7, 5), (14, 10)] {
            let out = resize(&src, 7, 5, w, h);
            let mean = out.iter().sum::<f32>() / out.len() as f32;
            assert!((mean - 0.5).abs() < 1e-5, "{w}x{h}: {mean}");
        }
    }

    #[test]
    fn filters_accept_a_single_point() {
        assert_eq!(blur(&[0.5], 1, 1, 3.0), [0.5]);
        assert_eq!(box_mean(&[0.5], 1, 1, 4), [0.5]);
        assert_eq!(sobel(&[0.5], 1, 1).size, [0.0]);
    }
}
