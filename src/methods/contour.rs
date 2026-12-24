//! CO: outlines. They read twice the resolution of the dots; true = line.

use super::dither::{Dots, threshold};
use crate::{
    filters::*,
    prep::{Memory, Scene},
};

/// Returns the brightness at twice the dots, and its size.
fn fine(s: &Scene) -> (Map, usize, usize) {
    (s.lum(4, 8), s.cols * 4, s.rows * 8)
}

/// Lights the lines in any background; only `--invert` changes that.
fn lines(s: &Scene, dots: Dots) -> Dots {
    dots.into_iter().map(|on| on != s.invert).collect()
}

fn ink_lines(s: &Scene, cut: f64) -> Dots {
    let (a, w, h) = fine(s);
    let [strength, hardness, ratio, ink] =
        ["strength", "hardness", "ratio", "ink"].map(|n| s.num(n));
    let (near, far) = (blur(&a, w, h, s.edge), blur(&a, w, h, s.edge * ratio));
    let edge = cut * 1.05;
    let lines = map2(&near, &far, |v, k| {
        let d = (strength + 1.0) * v - strength * k;
        if d >= edge {
            0.0
        } else {
            -(hardness * (d - edge)).tanh()
        }
    });
    threshold(&half(&lines, w, h), ink)
}

pub fn xdog(s: &Scene, _: &mut Memory) -> Dots {
    lines(s, ink_lines(s, s.cut))
}

pub fn dog(s: &Scene, _: &mut Memory) -> Dots {
    let (a, w, h) = fine(s);
    let cut = s.cut * s.num("sensitivity");
    lines(s, dark_lines(&a, w, h, s.edge, s.num("ratio"), cut))
}

/// Returns where the image is darker than around, at half the size of `a`.
pub fn dark_lines(a: &[f32], w: usize, h: usize, sigma: f64, ratio: f64, cut: f64) -> Dots {
    let (near, far) = (blur(a, w, h, sigma), blur(a, w, h, sigma * ratio));
    let d = half(&map2(&far, &near, |k, v| (k - v).max(0.0)), w, h);
    threshold(&d, percentile(&d, 0.98).max(0.01) * cut)
}

/// Returns thin lines at half the size of `a`. Weak ones, down to `low` of the strong ones, stay only when they touch
/// one of those.
pub fn canny(a: &[f32], w: usize, h: usize, sigma: f64, cut: f64, low: f64) -> Dots {
    let small = half(a, w, h);
    let (w, h) = (w / 2, h / 2);
    let g = sobel(&blur(&small, w, h, (sigma * 0.6).max(0.5)), w, h);
    let high = percentile(&g.size, 0.97).max(0.05) * cut;
    let low = high * low;
    let at = |x: i64, y: i64| {
        let inside = x >= 0 && y >= 0 && x < w as i64 && y < h as i64;
        if inside {
            g.size[y as usize * w + x as usize]
        } else {
            0.0
        }
    };
    let (mut thin, mut out, mut stack) = (vec![false; w * h], vec![false; w * h], Vec::new());
    for i in 0..w * h {
        let size = g.size[i];
        if (size as f64) < low {
            continue;
        }
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        let (dx, dy) = [(1, 0), (1, 1), (0, 1), (-1, 1)][sector(g.x[i], g.y[i])];
        if size >= at(x + dx, y + dy) && size > at(x - dx, y - dy) {
            thin[i] = true;
            if size as f64 >= high {
                out[i] = true;
                stack.push(i);
            }
        }
    }
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        for py in y.saturating_sub(1)..h.min(y + 2) {
            for px in x.saturating_sub(1)..w.min(x + 2) {
                let j = py * w + px;
                if thin[j] && !out[j] {
                    out[j] = true;
                    stack.push(j);
                }
            }
        }
    }
    out
}

/// Returns a line character by the direction of the edge, or `None` where there is no edge.
pub fn edge_chars(s: &Scene) -> Vec<Option<char>> {
    let (a, w, h) = fine(s);
    let g = sobel(&blur(&a, w, h, s.edge.max(0.6)), w, h);
    let cut = percentile(&g.size, 0.97).max(0.05) * s.cut;
    let needed = s.whole("votes");
    (0..s.cols * s.rows)
        .map(|k| {
            let (mut votes, mut n) = ([0.0f64; 4], 0);
            for j in 0..32 {
                let i = (k / s.cols * 8 + j / 4) * w + k % s.cols * 4 + j % 4;
                if g.size[i] as f64 > cut {
                    n += 1;
                    votes[sector(g.x[i], g.y[i])] += g.size[i] as f64;
                }
            }
            let mut best = 0;
            for v in 1..4 {
                if votes[v] > votes[best] {
                    best = v;
                }
            }
            (n >= needed).then_some(['|', '/', '-', '\\'][best])
        })
        .collect()
}

pub fn morphological(s: &Scene, _: &mut Memory) -> Dots {
    let (a, w, h) = fine(s);
    let small = half(&a, w, h);
    let (w, h) = (w / 2, h / 2);
    let b = blur(&small, w, h, s.num("smooth"));
    let r = round(s.edge).max(1.0) as i64;
    let disc: Vec<(i64, i64)> = (-r..=r)
        .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
        .filter(|(dx, dy)| dx * dx + dy * dy <= r * r)
        .collect();
    let m: Map = (0..w * h)
        .map(|i| {
            let (mut low, mut high) = (1.0f32, 0.0f32);
            for &(dx, dy) in &disc {
                let x = ((i % w) as i64 + dx).clamp(0, w as i64 - 1) as usize;
                let y = ((i / w) as i64 + dy).clamp(0, h as i64 - 1) as usize;
                let v = b[y * w + x];
                (low, high) = (low.min(v), high.max(v));
            }
            (high as f64 - low as f64) as f32
        })
        .collect();
    let cut = percentile(&m, 0.98).max(0.05) * s.cut;
    lines(s, threshold(&m, cut))
}

/// Groups the colors and draws only the borders between groups.
pub fn regions(s: &Scene, _: &mut Memory) -> Dots {
    let (w, h) = (s.cols * 2, s.rows * 4);
    let soft = s.color_maps(w, h).map(|k| blur(&k, w, h, 0.6 * s.edge));
    let points: Vec<Color> = triples(&soft).iter().map(oklab).collect();
    let (centers, label) = kmeans(&points, s.whole("colors"));
    let gap = s.num("gap") + s.cut * 0.16;
    let differ = |i: usize, j: usize| {
        let (a, b) = (label[i], label[j]);
        a != b && distance2(&centers[a], &centers[b]).sqrt() > gap
    };
    let dots =
        (0..w * h).map(|i| i % w < w - 1 && differ(i, i + 1) || i + w < w * h && differ(i, i + w));
    lines(s, dots.collect())
}

pub fn hatching(s: &Scene, _: &mut Memory) -> Dots {
    let (w, h) = (s.cols * 2, s.rows * 4);
    let line = ink_lines(s, s.cut * 0.8);
    let dark = map(&blur(&s.lum(2, 4), w, h, 0.8), |v| 1.0 - v);
    let (light, dense, space) = (s.num("light"), s.num("dark"), s.whole("spacing"));
    let dots = (0..w * h).map(|i| {
        let (x, y, d) = (i % w, i / w, dark[i] as f64);
        line[i]
            || d > light && (x + y) % space == 0
            || d > dense && (x + space * h - y) % space == 0
    });
    lines(s, dots.collect())
}
