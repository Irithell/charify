//! PR: reduction and preparation. A `Scene` is one frame ready for the methods.

use crate::{
    Code, DEFAULT_COLS, Error, Frame, Options, Result,
    filters::*,
    networks::deepaa,
    options::{Crop, Gray, LocalMode, Resize, Simplify},
    params::Params,
};
use std::{
    sync::{Arc, OnceLock},
    time::Instant,
};

/// What the network found in a frame.
pub struct Subject {
    /// How much each pixel belongs to the subject.
    pub mask: Map,
    /// Area to draw: x, y, width, and height.
    pub area: [usize; 4],
}

/// What stays the same, or passes from frame to frame, in one GIF.
#[derive(Clone, Default)]
pub struct Memory {
    /// Frames converted, with the current one.
    pub seen: usize,
    pub first: First,
    /// Cuts chosen from the first frame by methods that find their own.
    pub cuts: Option<Vec<f64>>,
    pub palette: Option<Vec<Color>>,
    pub last: Option<Last>,
    pub known: Arc<deepaa::Known>,
    /// Threads that a network may use.
    pub cores: usize,
    /// Moment after which the work stops.
    pub deadline: Option<Instant>,
}

/// What the first frame decides for the others when they are prepared.
#[derive(Clone, Copy, Default)]
pub struct First {
    pub flat: bool,
    levels: Option<(f64, f64)>,
    weights: Option<Color>,
}

/// The previous frame, for the TP methods.
#[derive(Clone, Default)]
pub struct Last {
    pub tone: Map,
    pub dots: Vec<bool>,
    pub shift: Vec<[i64; 2]>,
}

pub struct Scene<'a> {
    pub cols: usize,
    pub rows: usize,
    pub cut: f64,
    pub edge: f64,
    pub invert: bool,
    /// Name of the method, to find its parameters.
    algo: &'static str,
    options: &'a Options,
    channels: [Map; 3],
    /// Only when some pixel is transparent.
    alpha: Option<Map>,
    w: usize,
    h: usize,
    base: Map,
    dots_tone: OnceLock<Map>,
}

pub fn area(frame: &Frame, options: &Options) -> [usize; 4] {
    match options.crop {
        Crop::Margins => frame.margins,
        _ => {
            let (w, h) = frame.image.dimensions();
            [0, 0, w as usize, h as usize]
        }
    }
}

/// Returns the columns and rows of a drawing of an image of `w` by `h` pixels.
pub fn size(options: &Options, w: usize, h: usize) -> (usize, usize) {
    let shape = h as f64 / w as f64 / options.cell_height;
    let rows_for =
        |cols: usize| (round((cols * h) as f64 / w as f64 / options.cell_height) as usize).max(1);
    let cols_for = |rows: usize| (round(rows as f64 / shape) as usize).max(1);
    match (options.cols, options.rows) {
        (None, None) => (DEFAULT_COLS, rows_for(DEFAULT_COLS)),
        (Some(cols), None) => (cols, rows_for(cols)),
        (None, Some(rows)) => (cols_for(rows), rows),
        (Some(cols), Some(rows)) if options.stretch => (cols, rows),
        (Some(cols), Some(rows)) => match rows_for(cols) {
            fits if fits <= rows => (cols, fits),
            _ => (cols_for(rows).min(cols), rows),
        },
    }
}

impl<'a> Scene<'a> {
    pub fn new(
        frame: &Frame,
        subject: Option<&Subject>,
        options: &'a Options,
        algo: &'static str,
        first: &mut First,
    ) -> Result<Self> {
        let params = &options.params;
        let [x0, y0, bw, bh] = subject.map_or_else(|| area(frame, options), |s| s.area);
        let (cols, rows) = size(options, bw, bh);
        let limit = options.side_limit();
        if cols.max(rows) > limit {
            return Err(Error::new(
                Code::TooLarge,
                format!(
                    "the drawing would have {cols} columns and {rows} rows; the limit is {limit}. Use fewer, or --max-side"
                ),
            ));
        }
        let max = match options.simplify {
            Simplify::None => params.whole("work", "size"),
            Simplify::Bilateral => params.whole("bilateral", "size"),
            Simplify::Guided => params.whole("guided", "size"),
            Simplify::Kuwahara => params.whole("kuwahara", "size"),
            Simplify::L0 => params.whole("l0", "size"),
        };
        let shrink = max as f64 / bw.max(bh) as f64;
        let fit = |n: usize| (round(n as f64 * shrink) as usize).max(1);
        let (w, h) = if shrink < 1.0 {
            (fit(bw), fit(bh))
        } else {
            (bw, bh)
        };

        let stride = frame.image.width() as usize * 4;
        let px = frame.image.as_raw();
        // each pixel with its opacity
        let pixels = || {
            (y0..y0 + bh).flat_map(move |y| {
                let row = &px[y * stride + x0 * 4..y * stride + (x0 + bw) * 4];
                row.chunks_exact(4).enumerate().map(move |(x, p)| {
                    let shown = subject.map_or(1.0, |s| s.mask[y * stride / 4 + x0 + x] as f64);
                    (p, p[3] as f64 / 255.0 * shown)
                })
            })
        };
        let reduce = |m: Map| {
            if shrink < 1.0 {
                resize(&m, bw, bh, w, h)
            } else {
                m
            }
        };
        let back = if options.light { 255.0 } else { 0.0 };
        let mut channels = [0, 1, 2].map(|k| {
            let channel =
                pixels().map(|(p, a)| ((p[k] as f64 * a + back * (1.0 - a)) / 255.0) as f32);
            reduce(channel.collect())
        });
        let alpha = pixels()
            .any(|(_, a)| a < 1.0)
            .then(|| reduce(pixels().map(|(_, a)| a as f32).collect()));

        match options.simplify {
            Simplify::None => {}
            Simplify::Bilateral => channels = bilateral(&channels, w, h, params),
            Simplify::Guided => {
                channels = {
                    let (radius, epsilon) = (
                        params.whole("guided", "radius"),
                        params.num("guided", "epsilon"),
                    );
                    channels.map(|c| guided(&c, w, h, radius, epsilon))
                }
            }
            Simplify::Kuwahara => {
                channels = kuwahara(&channels, w, h, params.whole("kuwahara", "radius"))
            }
            Simplify::L0 => channels = smooth_l0(&channels, w, h, params.num("l0", "lambda")),
        }

        let q = match options.gray {
            Gray::Luma => [0.2126, 0.7152, 0.0722], // PR07: Rec. 709
            Gray::Contrast => *first
                .weights
                .get_or_insert_with(|| contrast_weights(&channels, w, h)),
        };
        let gray: Map = (0..w * h)
            .map(|i| (0..3).map(|k| q[k] * channels[k][i] as f64).sum::<f64>() as f32)
            .collect();
        // PR09, measured only on the first frame (TP01)
        let (low, high) = *first.levels.get_or_insert_with(|| {
            let (sw, sh) = (w.min(200), h.min(200));
            let s = resize(&gray, w, h, sw, sh);
            let end = |name| percentile(&s, params.num("levels", name));
            let ends = (end("low"), end("high"));
            first.flat = ends.1 - ends.0 < 0.04;
            if first.flat || !options.levels {
                (0.0, 1.0)
            } else {
                ends
            }
        });
        Ok(Self {
            cols,
            rows,
            cut: options.threshold,
            edge: options.edge,
            invert: options.invert,
            base: map(&gray, |v| clamp01((v - low) / (high - low))),
            algo,
            options,
            channels,
            alpha,
            w,
            h,
            dots_tone: OnceLock::new(),
        })
    }

    /// Returns a number from the parameters of the method.
    pub fn num(&self, name: &str) -> f64 {
        self.options.params.num(self.algo, name)
    }

    /// Returns a whole number from the parameters of the method.
    pub fn whole(&self, name: &str) -> usize {
        self.options.params.whole(self.algo, name)
    }

    /// Returns a switch from the parameters of the method.
    pub fn switch(&self, name: &str) -> bool {
        self.options.params.switch(self.algo, name)
    }

    /// Returns the characters that the method draws with.
    pub fn letters(&self) -> Vec<char> {
        self.options.params.letters(self.algo)
    }

    fn adjust(&self, v: f64) -> f64 {
        clamp01((v - 0.5) * self.options.contrast + 0.5 + self.options.bright)
    }

    fn reduced(&self, w: usize, h: usize) -> Map {
        let (a, sw, sh) = (&self.base, self.w, self.h);
        let all = [sw, sh, w, h];
        match self.options.resize {
            Resize::Lanczos => resize_kernel(a, all, lanczos3, 3.0),
            Resize::Mitchell => resize_kernel(a, all, mitchell, 2.0),
            Resize::Linear => map(&resize(&map(a, linear), sw, sh, w, h), gamma),
            Resize::Content if 2 * sw > 3 * w && 2 * sh > 3 * h => content(a, all),
            _ => resize(a, sw, sh, w, h),
        }
    }

    /// Returns only the brightness, with x by y samples per cell.
    pub fn lum(&self, x: usize, y: usize) -> Map {
        map(&self.reduced(self.cols * x, self.rows * y), |v| {
            self.adjust(v)
        })
    }

    /// Returns the brightness after the whole preparation, with x by y samples per cell. 1 = lit.
    pub fn tone(&self, x: usize, y: usize) -> Map {
        if (x, y) == (2, 4) {
            self.dots_tone.get_or_init(|| self.prepare(2, 4)).clone()
        } else {
            self.prepare(x, y)
        }
    }

    fn prepare(&self, x: usize, y: usize) -> Map {
        let (w, h) = (self.cols * x, self.rows * y);
        let Options { local, sharp, .. } = *self.options;
        let params = &self.options.params;
        let mut a = self.reduced(w, h);
        if local > 0.0 && self.options.local_mode == LocalMode::Clahe {
            a = clahe(
                &a,
                w,
                h,
                local,
                params.whole("clahe", "tiles"),
                params.num("clahe", "limit"),
            ); // PR11
        } else if local > 0.0 {
            // PR10
            let target = params.num("stats", "target");
            let (mean, dev) = local_stats(
                &a,
                w,
                h,
                (w as f64 / params.num("stats", "regions")).max(1.5),
            );
            for ((v, &m), &d) in a.iter_mut().zip(&mean).zip(&dev) {
                let (p, m, d) = (*v as f64, m as f64, d as f64);
                let even = clamp01(m * 0.4 + 0.3 + (p - m) * target / (d + 0.06));
                *v = (p + local * (even - p)) as f32;
            }
        }
        if sharp > 0.0 {
            // PR12
            let soft = blur(
                &a,
                w,
                h,
                (params.num("sharpen", "radius") * x.max(y) as f64).max(0.7),
            );
            a = map2(&a, &soft, |v, b| v + sharp * (v - b));
        }
        if self.options.light != self.options.invert {
            map(&a, |v| 1.0 - self.adjust(v))
        } else {
            map(&a, |v| self.adjust(v))
        }
    }

    pub fn color_maps(&self, w: usize, h: usize) -> [Map; 3] {
        [0, 1, 2].map(|k| resize(&self.channels[k], self.w, self.h, w, h))
    }

    pub fn colors(&self, w: usize, h: usize) -> Vec<Color> {
        triples(&self.color_maps(w, h))
    }

    /// Returns which cells have nothing but transparent pixels.
    pub fn hidden(&self) -> Option<Vec<bool>> {
        let alpha = resize(self.alpha.as_ref()?, self.w, self.h, self.cols, self.rows);
        Some(alpha.iter().map(|&a| a < 0.002).collect())
    }

    /// Returns a summary used to tell whether two frames look the same.
    pub fn look(&self) -> Map {
        let mut look = self.tone(2, 4);
        look.extend(self.color_maps(self.cols, self.rows).concat());
        look
    }
}

fn lanczos3(x: f64) -> f64 {
    let sinc = |x: f64| {
        let p = std::f64::consts::PI * x;
        if x == 0.0 { 1.0 } else { p.sin() / p }
    };
    if x.abs() < 3.0 {
        sinc(x) * sinc(x / 3.0)
    } else {
        0.0
    }
}

fn mitchell(x: f64) -> f64 {
    let x = x.abs();
    if x < 1.0 {
        (7.0 * x.powi(3) - 12.0 * x * x + 16.0 / 3.0) / 6.0
    } else if x < 2.0 {
        (-7.0 / 3.0 * x.powi(3) + 12.0 * x * x - 20.0 * x + 32.0 / 3.0) / 6.0
    } else {
        0.0
    }
}

/// PR06 (Kopf): reduces with a kernel per output point that moves and sticks to similar tones.
fn content(src: &[f32], [sw, sh, w, h]: [usize; 4]) -> Map {
    let (sx, sy) = (sw as f64 / w as f64, sh as f64 / h as f64);
    let mut value = resize(src, sw, sh, w, h);
    let home = |k: usize| (((k % w) as f64 + 0.5) * sx, ((k / w) as f64 + 0.5) * sy);
    let mut center: Vec<(f32, f32)> = (0..w * h)
        .map(home)
        .map(|(x, y)| (x as f32, y as f32))
        .collect();
    let each = |center: (f32, f32), value: f32, f: &mut dyn FnMut(usize, usize, usize, f64)| {
        let (cx, cy) = (center.0 as f64, center.1 as f64);
        let range = |c: f64, s: f64, n: usize| {
            (c - s * 1.2).floor().max(0.0) as usize..(c + s * 1.2).min(n as f64).ceil() as usize
        };
        for y in range(cy, sy, sh) {
            let dy = (y as f64 + 0.5 - cy) / sy;
            for x in range(cx, sx, sw) {
                let i = y * sw + x;
                let dx = (x as f64 + 0.5 - cx) / sx;
                let d = src[i] as f64 - value as f64;
                f(i, x, y, (-(dx * dx + dy * dy) * 2.2 - d * d * 25.0).exp());
            }
        }
    };
    for _ in 0..4 {
        let mut total = vec![1e-9f32; sw * sh];
        for k in 0..w * h {
            each(center[k], value[k], &mut |i, _, _, q| {
                total[i] = (total[i] as f64 + q) as f32;
            });
        }
        let mut next = value.clone();
        for k in 0..w * h {
            let (mut s, mut v, mut px, mut py) = (0.0, 0.0, 0.0, 0.0);
            each(center[k], value[k], &mut |i, x, y, q| {
                let q = q / total[i] as f64;
                s += q;
                v += q * src[i] as f64;
                px += q * (x as f64 + 0.5);
                py += q * (y as f64 + 0.5);
            });
            if s > 1e-6 {
                next[k] = (v / s) as f32;
                let (x, y) = home(k);
                center[k] = (
                    (px / s).clamp(x - sx / 4.0, x + sx / 4.0) as f32,
                    (py / s).clamp(y - sy / 4.0, y + sy / 4.0) as f32,
                );
            }
        }
        value = next;
    }
    value
}

/// PR08: returns the weights of red, green, and blue that best keep the difference between near and distant colors.
fn contrast_weights(channels: &[Map; 3], w: usize, h: usize) -> Color {
    const N: usize = 48;
    let small = triples(&[0, 1, 2].map(|k| resize(&channels[k], w, h, N, N)));
    let lab: Vec<Color> = small.iter().map(oklab).collect();
    let mut random = Random(7);
    let mut pairs = Vec::new();
    for i in 0..N * N {
        if (i + 1) % N != 0 {
            pairs.push((i, i + 1));
        }
        pairs.push((i, (random.next() * (N * N) as f64) as usize));
    }
    let far: Vec<_> = pairs
        .into_iter()
        .map(|(a, b)| (a, b, distance2(&lab[a], &lab[b]).sqrt()))
        .filter(|p| p.2 > 0.03)
        .collect();
    let (mut best, mut pick) = (f64::NEG_INFINITY, [0.2126, 0.7152, 0.0722]);
    for r in 0..=10 {
        for g in 0..=10 - r {
            let q = [r, g, 10 - r - g].map(|v| v as f64 / 10.0);
            let score: f64 = far
                .iter()
                .map(|&(a, b, d)| {
                    let gap: f64 = (0..3).map(|k| q[k] * (small[a][k] - small[b][k])).sum();
                    ((-(gap.abs() - d).powi(2) / 0.02).exp() + 1e-3).ln()
                })
                .sum();
            if score > best {
                (best, pick) = (score, q);
            }
        }
    }
    pick
}

fn clahe(a: &[f32], w: usize, h: usize, amount: f64, tiles: usize, limit: f64) -> Map {
    const B: usize = 64;
    let bin = |v: f32| ((clamp01(v as f64) * B as f64) as usize).min(B - 1);
    let mut maps: Vec<[f32; B]> = Vec::new();
    for t in 0..tiles * tiles {
        let (tx, ty) = (t % tiles, t / tiles);
        let (mut hist, mut n) = ([0.0f32; B], 0.0f64);
        for y in ty * h / tiles..(ty + 1) * h / tiles {
            for x in tx * w / tiles..(tx + 1) * w / tiles {
                hist[bin(a[y * w + x])] += 1.0;
                n += 1.0;
            }
        }
        let top = limit * n / B as f64;
        let mut extra = 0.0;
        for v in hist.iter_mut().filter(|v| **v as f64 > top) {
            extra += *v as f64 - top;
            *v = top as f32;
        }
        let mut sum = 0.0;
        maps.push(std::array::from_fn(|i| {
            if n == 0.0 {
                return (i as f64 / B as f64) as f32;
            }
            sum += hist[i] as f64 + extra / B as f64;
            (sum / n) as f32
        }));
    }
    let side = |i: usize, n: usize| {
        let f = ((i as f64 + 0.5) * tiles as f64 / n as f64 - 0.5).clamp(0.0, (tiles - 1) as f64);
        let at = (f as usize).min(tiles.saturating_sub(2));
        (at, f - at as f64)
    };
    (0..w * h)
        .map(|i| {
            let ((x, p), (y, q)) = (side(i % w, w), side(i / w, h));
            // with a single tile there is no neighbor to mix with
            let last = tiles - 1;
            let at = |x: usize, y: usize| maps[y.min(last) * tiles + x.min(last)][bin(a[i])] as f64;
            let m = (at(x, y) * (1.0 - p) + at(x + 1, y) * p) * (1.0 - q)
                + (at(x, y + 1) * (1.0 - p) + at(x + 1, y + 1) * p) * q;
            let v = a[i] as f64;
            (v + amount * (m - v)) as f32
        })
        .collect()
}

fn bilateral(ch: &[Map; 3], w: usize, h: usize, params: &Params) -> [Map; 3] {
    let r = params.whole("bilateral", "radius");
    let (space, tone) = (
        params.num("bilateral", "space"),
        params.num("bilateral", "tone"),
    );
    let mut out = [0, 1, 2].map(|_| vec![0.0f32; w * h]);
    for i in 0..w * h {
        let (x, y) = (i % w, i / w);
        let here = [0, 1, 2].map(|k| ch[k][i] as f64);
        let (mut total, mut sum) = (0.0, [0.0; 3]);
        for py in y.saturating_sub(r)..h.min(y + r + 1) {
            for px in x.saturating_sub(r)..w.min(x + r + 1) {
                let there = [0, 1, 2].map(|k| ch[k][py * w + px] as f64);
                let far = (px.abs_diff(x).pow(2) + py.abs_diff(y).pow(2)) as f64;
                let q = (-far / space - distance2(&here, &there) / tone).exp();
                total += q;
                (0..3).for_each(|k| sum[k] += q * there[k]);
            }
        }
        (0..3).for_each(|k| out[k][i] = (sum[k] / total) as f32);
    }
    out
}

fn guided(c: &[f32], w: usize, h: usize, r: usize, epsilon: f64) -> Map {
    let mean = box_mean(c, w, h, r);
    let square = box_mean(&map(c, |v| v * v), w, h, r);
    let slope = map2(&mean, &square, |m, s| {
        let v = (s - m * m).max(0.0);
        v / (v + epsilon)
    });
    let a = box_mean(&slope, w, h, r);
    let b = box_mean(&map2(&slope, &mean, |q, m| m * (1.0 - q)), w, h, r);
    let scaled: Vec<f64> = a
        .iter()
        .zip(c)
        .map(|(&a, &v)| a as f64 * v as f64)
        .collect();
    scaled
        .iter()
        .zip(&b)
        .map(|(s, &b)| (s + b as f64) as f32)
        .collect()
}

fn kuwahara(ch: &[Map; 3], w: usize, h: usize, half: usize) -> [Map; 3] {
    let gray: Map = (0..w * h)
        .map(|i| {
            let [r, g, b] = [0, 1, 2].map(|k| ch[k][i] as f64);
            (0.2126 * r + 0.7152 * g + 0.0722 * b) as f32
        })
        .collect();
    let mean = box_mean(&gray, w, h, half);
    let square = box_mean(&map(&gray, |v| v * v), w, h, half);
    let pick: Vec<usize> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let (left, right) = (x.saturating_sub(half), (x + half).min(w - 1));
            let (up, down) = (y.saturating_sub(half) * w, (y + half).min(h - 1) * w);
            let (mut best, mut at) = (f64::INFINITY, i);
            for j in [up + left, up + right, down + left, down + right] {
                let v = square[j] as f64 - (mean[j] as f64).powi(2);
                if v < best {
                    (best, at) = (v, j);
                }
            }
            at
        })
        .collect();
    [0, 1, 2].map(|k| {
        let m = box_mean(&ch[k], w, h, half);
        pick.iter().map(|&j| m[j]).collect()
    })
}

/// PR16: L0 smoothing. Clears weak gradients and rebuilds the image by conjugate gradient.
fn smooth_l0(ch: &[Map; 3], w: usize, h: usize, lambda: f64) -> [Map; 3] {
    let n = w * h;
    let dx = |a: &[f32], i: usize| {
        if i % w < w - 1 {
            a[i + 1] as f64 - a[i] as f64
        } else {
            0.0
        }
    };
    let dy = |a: &[f32], i: usize| {
        if i < n - w {
            a[i + w] as f64 - a[i] as f64
        } else {
            0.0
        }
    };
    let back = |gx: &[f32], gy: &[f32]| -> Map {
        (0..n)
            .map(|i| {
                let left = if i % w > 0 { gx[i - 1] as f64 } else { 0.0 };
                let right = if i % w < w - 1 { gx[i] as f64 } else { 0.0 };
                let up = if i >= w { gy[i - w] as f64 } else { 0.0 };
                let down = if i < n - w { gy[i] as f64 } else { 0.0 };
                (left - right + up - down) as f32
            })
            .collect()
    };
    let dot = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(&p, &q)| p as f64 * q as f64)
            .sum::<f64>()
    };
    let mut out = ch.clone();
    let mut beta = 2.0 * lambda;
    while beta < 1e3 {
        let keep: Vec<bool> = (0..n)
            .map(|i| {
                let g: f64 = out
                    .iter()
                    .map(|s| dx(s, i).powi(2) + dy(s, i).powi(2))
                    .sum();
                g > lambda / beta
            })
            .collect();
        let gradient = |a: &[f32], all: bool| -> (Map, Map) {
            let on = |i: usize, v: f64| if all || keep[i] { v as f32 } else { 0.0 };
            (
                (0..n).map(|i| on(i, dx(a, i))).collect(),
                (0..n).map(|i| on(i, dy(a, i))).collect(),
            )
        };
        let apply = |a: &[f32]| -> Map {
            let (gx, gy) = gradient(a, true);
            map2(a, &back(&gx, &gy), |v, q| v + beta * q)
        };
        for k in 0..3 {
            let (gx, gy) = gradient(&out[k], false);
            let goal = map2(&ch[k], &back(&gx, &gy), |v, q| v + beta * q);
            let x = &mut out[k];
            let mut r = map2(&goal, &apply(x), |a, b| a - b);
            let mut p = r.clone();
            let mut rr = dot(&r, &r);
            for _ in 0..10 {
                if rr <= 1e-5 {
                    break;
                }
                let ap = apply(&p);
                let step = rr / dot(&p, &ap);
                for i in 0..n {
                    x[i] = (x[i] as f64 + step * p[i] as f64) as f32;
                    r[i] = (r[i] as f64 - step * ap[i] as f64) as f32;
                }
                let next = dot(&r, &r);
                p = map2(&r, &p, |r, p| r + next / rr * p);
                rr = next;
            }
        }
        beta *= 3.0;
    }
    out.map(|m| map(&m, clamp01))
}
