//! GL: letters. Their shapes were measured on the Hack font.

use super::{
    blocks::ramp,
    contour::{canny, edge_chars},
    dither::{Errors, FLOYD, Flow, walk},
};
use crate::{
    filters::*,
    font,
    params::{ASCII, WIDE},
    prep::{Memory, Scene},
};
use std::sync::LazyLock;

/// The image inside one cell.
pub struct Sample<const N: usize> {
    pub ink: [f32; N],
    mean: f64,
}

pub trait Candidate {
    fn char(&self) -> char;
}

/// Returns the cheapest candidate for each cell of `cw` by `ch` samples; the first one wins a tie. `cost` gets the
/// best value so far and may stop when it is reached.
pub fn best_match<C: Candidate, const N: usize>(
    s: &Scene,
    a: &[f32],
    cw: usize,
    ch: usize,
    set: &[C],
    cost: impl Fn(&Sample<N>, &C, f64) -> f64,
) -> Vec<char> {
    let w = s.cols * cw;
    (0..s.cols * s.rows)
        .map(|k| {
            let from = k / s.cols * ch * w + k % s.cols * cw;
            let ink: [f32; N] = std::array::from_fn(|i| a[from + i / cw * w + i % cw]);
            let mean = ink.iter().map(|&v| v as f64 / N as f64).sum();
            let cell = Sample { ink, mean };
            let (mut best, mut pick) = (f64::INFINITY, ' ');
            for c in set {
                let e = cost(&cell, c, best);
                if e < best {
                    (best, pick) = (e, c.char());
                }
            }
            pick
        })
        .collect()
}

#[derive(Clone)]
struct Glyph {
    char: char,
    ink: Map,
    mean: f64,
}

impl Candidate for Glyph {
    fn char(&self) -> char {
        self.char
    }
}

/// Shapes measured on the Hack font.
struct Font {
    /// 4×8 samples of the 95 ASCII, measured at half the size. Only GL03 uses it.
    small: Vec<Glyph>,
    /// 4×8 samples of the ASCII, the box lines and the narrow katakana.
    wide: Vec<Glyph>,
    /// 8×16 samples of the ASCII.
    fine: Vec<Glyph>,
}

/// Written by `tests/reference.sh glyphs`: the three tables in a row, as 32-bit floats.
static FONT: LazyLock<Font> = LazyLock::new(|| {
    let mut values = include_bytes!("glyphs.bin")
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b));
    let mut table = |chars: &mut dyn Iterator<Item = char>, size: usize| -> Vec<Glyph> {
        chars
            .map(|char| {
                let ink: Map = values.by_ref().take(size).collect();
                let mean = ink.iter().map(|&v| v as f64).sum::<f64>() / size as f64;
                Glyph { char, ink, mean }
            })
            .collect()
    };
    Font {
        small: table(&mut ASCII.chars(), 32),
        wide: table(&mut WIDE.chars(), 32),
        fine: table(&mut ASCII.chars(), 128),
    }
});

/// Returns the shapes of `letters`. What is not in `measured` is measured now, in the fonts of the program.
fn shapes(letters: &[char], measured: &[Glyph], w: usize, h: usize) -> Vec<Glyph> {
    let shape = |&char: &char| match measured.iter().find(|g| g.char == char) {
        Some(g) => g.clone(),
        None => {
            // four times larger
            let ink = resize(&font::mask(char, w * 4, h * 4), w * 4, h * 4, w, h);
            let mean = ink.iter().map(|&v| v as f64).sum::<f64>() / ink.len() as f64;
            Glyph { char, ink, mean }
        }
    };
    letters.iter().map(shape).collect()
}

/// Returns how much of the cell a letter paints. One that no font has counts as a full cell.
pub fn share(char: char) -> f64 {
    match FONT.wide.iter().any(|g| g.char == char) || font::has(char) {
        true => shapes(&[char], &FONT.wide, 4, 8)[0].mean,
        false => 1.0,
    }
}

/// Divides the ink so that the fullest letter is worth `1 / room`.
fn normalized(set: &[Glyph], room: f64) -> Vec<Glyph> {
    let top = set.iter().fold(1e-9, |m: f64, g| m.max(g.mean)) * room;
    set.iter()
        .map(|g| Glyph {
            char: g.char,
            ink: map(&g.ink, |v| v / top),
            mean: g.mean / top,
        })
        .collect()
}

/// Uses the letters as steps of brightness.
pub fn ramp_letters(s: &Scene, _: &mut Memory) -> Vec<char> {
    ramp(s, &s.letters())
}

fn by_shape(s: &Scene, measured: &[Glyph]) -> Vec<char> {
    let set = normalized(&shapes(&s.letters(), measured, 4, 8), s.num("room"));
    let tone = s.num("tone");
    best_match(
        s,
        &s.tone(4, 8),
        4,
        8,
        &set,
        |cell: &Sample<32>, g, best| {
            squares(&cell.ink, &g.ink, tone * (cell.mean - g.mean).powi(2), best)
        },
    )
}

pub fn shape(s: &Scene, _: &mut Memory) -> Vec<char> {
    by_shape(s, &FONT.small)
}

pub fn shape_wide(s: &Scene, _: &mut Memory) -> Vec<char> {
    by_shape(s, &FONT.wide)
}

pub fn ramp_edges(s: &Scene, m: &mut Memory) -> Vec<char> {
    let fill = ramp_letters(s, m);
    let edges = edge_chars(s);
    edges
        .into_iter()
        .zip(fill)
        .map(|(e, f)| e.unwrap_or(f))
        .collect()
}

pub fn ramp_measured(s: &Scene, _: &mut Memory) -> Vec<char> {
    let mut set: Vec<(f64, char)> = {
        let set = shapes(&s.letters(), &FONT.wide, 4, 8);
        set.iter().map(|g| (g.mean, g.char)).collect()
    };
    set.sort_by(|a, b| a.0.total_cmp(&b.0));
    let top = set[set.len() - 1].0.max(1e-9);
    let closest = |&v: &f32| {
        let far = |g: &(f64, char)| (g.0 / top - v as f64).abs();
        let first = |b: (f64, char), g: &(f64, char)| if far(g) < far(&b) { *g } else { b };
        set.iter().fold(set[0], first).1
    };
    s.tone(1, 1).iter().map(closest).collect()
}

/// Six circles per cell; the left ones are a little lower.
const CIRCLES: [(f64, f64); 6] = [
    (0.28, 0.22),
    (0.72, 0.16),
    (0.28, 0.53),
    (0.72, 0.47),
    (0.28, 0.84),
    (0.72, 0.78),
];

/// The 8×16 samples inside each circle.
static CIRCLE_MASKS: LazyLock<[Vec<usize>; 6]> = LazyLock::new(|| {
    CIRCLES.map(|(cx, cy)| {
        let inside = |i: &usize| {
            let dx = ((i % 8) as f64 + 0.5) / 8.0 - cx;
            let dy = ((i / 8) as f64 + 0.5) / 16.0 * 2.0 - cy * 2.0;
            dx * dx + dy * dy < 0.09
        };
        (0..128).filter(inside).collect()
    })
});

fn six_numbers(ink: &[f32]) -> [f64; 6] {
    let masks = &*CIRCLE_MASKS;
    std::array::from_fn(|k| {
        let sum: f64 = masks[k].iter().map(|&i| ink[i] as f64).sum();
        sum / masks[k].len() as f64
    })
}

pub fn six_vectors(s: &Scene, _: &mut Memory) -> Vec<char> {
    let raw: Vec<_> = shapes(&s.letters(), &FONT.fine, 8, 16)
        .iter()
        .map(|g| (g.char, six_numbers(&g.ink)))
        .collect();
    let top: [f64; 6] = std::array::from_fn(|k| raw.iter().fold(1e-9, |m: f64, g| m.max(g.1[k])));
    let set: Vec<(char, [f64; 6])> = raw
        .into_iter()
        .map(|(c, v)| (c, std::array::from_fn(|k| v[k] / top[k])))
        .collect();
    let (contrast, border) = (s.num("contrast"), s.num("edge"));
    let (w, h) = (s.cols * 8, s.rows * 16);
    let a = s.tone(8, 16);
    let peak = |v: &[f64; 6]| v.iter().fold(1e-3, |m: f64, &q| m.max(q));
    (0..s.cols * s.rows)
        .map(|cell| {
            let (x, y) = (cell % s.cols, cell / s.cols);
            let ink: [f32; 128] = std::array::from_fn(|i| a[(y * 16 + i / 8) * w + x * 8 + i % 8]);
            // each circle is compared with a point just outside the cell, which sharpens the borders
            let inner = six_numbers(&ink);
            let v: [f64; 6] = std::array::from_fn(|k| {
                let (cx, cy) = CIRCLES[k];
                let oy = round((y as f64 + cy + (cy - 0.5) * 0.9) * 16.0);
                let ox = round((x as f64 + cx + if cx < 0.5 { -0.5 } else { 0.5 }) * 8.0);
                let outer = a[oy.clamp(0.0, (h - 1) as f64) as usize * w
                    + ox.clamp(0.0, (w - 1) as f64) as usize] as f64;
                let m = inner[k].max(outer).max(1e-3);
                (inner[k] / m).powf(border) * m
            });
            let m = peak(&v);
            let v = v.map(|q| (q / m).powf(contrast) * m);
            let (mut best, mut pick) = (f64::INFINITY, ' ');
            for (char, g) in &set {
                let e: f64 = (0..6).map(|k| (v[k] - g[k]).powi(2)).sum();
                if e < best {
                    (best, pick) = (e, *char);
                }
            }
            pick
        })
        .collect()
}

/// Raises to `power`. A whole power goes through `powi`, because the last digit may differ.
fn tone_weight(light: f64, power: f64) -> f64 {
    if power.fract() == 0.0 {
        light.powi(power as i32)
    } else {
        light.powf(power)
    }
}

struct Structure {
    char: char,
    /// Distance of each sample to the mean.
    ink: Vec<f64>,
    mean: f64,
    spread: f64,
}

impl Structure {
    fn new(char: char, ink: &[f32]) -> Self {
        let n = ink.len() as f64;
        let mean = ink.iter().map(|&v| v as f64 / n).sum();
        let ink: Vec<f64> = ink.iter().map(|&v| v as f64 - mean).collect();
        let spread = ink.iter().map(|v| v * v / n).sum();
        Self {
            char,
            ink,
            mean,
            spread,
        }
    }
}

/// Compares by SSIM: brightness, contrast, and structure.
pub fn ssim(s: &Scene, _: &mut Memory) -> Vec<char> {
    let tone = s.num("tone");
    let set: Vec<Structure> = normalized(&shapes(&s.letters(), &FONT.wide, 4, 8), s.num("room"))
        .iter()
        .map(|g| Structure::new(g.char, &g.ink))
        .collect();
    let a = s.tone(4, 8);
    let w = s.cols * 4;
    (0..s.cols * s.rows)
        .map(|k| {
            let from = k / s.cols * 8 * w + k % s.cols * 4;
            let cell: [f32; 32] = std::array::from_fn(|i| a[from + i / 4 * w + i % 4]);
            let p = Structure::new(' ', &cell);
            let (mut best, mut pick) = (f64::INFINITY, ' ');
            for g in &set {
                // the structure can never be better than this
                let hope = 2.0 * (p.spread * g.spread).sqrt() + 0.15 + 1e-9;
                let light =
                    (2.0 * p.mean * g.mean + 0.002) / (p.mean * p.mean + g.mean * g.mean + 0.002);
                let scale = tone_weight(light, tone) / (p.spread + g.spread + 0.15);
                if -scale * hope >= best {
                    continue;
                }
                let cov: f64 = p.ink.iter().zip(&g.ink).map(|(a, b)| a * b / 32.0).sum();
                let e = -scale * (2.0 * cov + 0.15);
                if e < best {
                    (best, pick) = (e, g.char);
                }
            }
            pick
        })
        .collect()
}

/// Log-polar count of the lit samples around 8 points of an 8×16 cell.
type Polar = [u8; 192];

/// For each of the 128 samples, the place it counts at around each of the 8 points.
static POLAR_BINS: LazyLock<Vec<[Option<u8>; 8]>> = LazyLock::new(|| {
    let bin = |i: usize, k: usize| {
        let (cx, cy) = (
            if k & 1 == 1 { 6.0 } else { 2.0 },
            ((k >> 1) * 4 + 2) as f64,
        );
        let (dx, dy) = ((i % 8) as f64 + 0.5 - cx, (i / 8) as f64 + 0.5 - cy);
        let ring = [1.6, 3.6, 7.0].iter().position(|&r| dx.hypot(dy) < r)?;
        let turn = round(dy.atan2(dx) / std::f64::consts::PI * 4.0) as i64 + 8;
        Some((k * 24 + ring * 8 + (turn & 7) as usize) as u8)
    };
    (0..128)
        .map(|i| std::array::from_fn(|k| bin(i, k)))
        .collect()
});

fn polar(on: impl Iterator<Item = usize>) -> (Polar, i32) {
    let (mut hist, mut n) = ([0; 192], 0);
    for i in on {
        n += 1;
        for bin in POLAR_BINS[i].iter().flatten() {
            hist[*bin as usize] += 1;
        }
    }
    (hist, n)
}

/// Compares the shape of the line and accepts small shifts, like an artist (AISS).
pub fn structure(s: &Scene, _: &mut Memory) -> Vec<char> {
    let lit = |g: &Glyph| {
        let top = g.ink.iter().fold(0.01, |m: f64, &v| m.max(v as f64));
        let ink = g.ink.iter().enumerate();
        let on = ink.filter(|(_, v)| **v as f64 > top * 0.55 && top > 0.2);
        let (hist, n) = polar(on.map(|(i, _)| i));
        (g.char, hist, n)
    };
    let set: Vec<(char, Polar, i32)> = shapes(&s.letters(), &FONT.fine, 8, 16)
        .iter()
        .map(lit)
        .collect();
    let w = s.cols * 8;
    let line = canny(
        &s.lum(16, 32),
        w * 2,
        s.rows * 32,
        s.edge * 2.0,
        s.cut * s.num("high"),
        s.num("low"),
    );
    (0..s.cols * s.rows)
        .map(|k| {
            let from = k / s.cols * 16 * w + k % s.cols * 8;
            let (hist, n) = polar((0..128).filter(|i| line[from + i / 8 * w + i % 8]));
            let (mut best, mut pick) = (f64::INFINITY, ' ');
            for (char, g, m) in &set {
                let e = if n < 4 {
                    *m as f64
                } else {
                    let far: u32 = hist.iter().zip(g).map(|(a, b)| a.abs_diff(*b) as u32).sum();
                    far as f64 / (n + m) as f64
                };
                if e < best {
                    (best, pick) = (e, *char);
                }
            }
            pick
        })
        .collect()
}

pub fn ramp_diffused(s: &Scene, _: &mut Memory) -> Vec<char> {
    let letters = s.letters();
    let top = (letters.len() - 1) as f64;
    let flow = Flow::of(s);
    let mut g = Errors::new(&s.tone(1, 1), s.cols, s.rows);
    let mut out = vec![' '; s.cols * s.rows];
    walk(s.cols, s.rows, flow.snake, |i, x, y, dir| {
        let k = round(g.at(i) * top).clamp(0.0, top);
        let e = (g.at(i) - k / top) * flow.strength;
        for &(dx, dy, q) in FLOYD {
            g.add(x + dx * dir, y + dy, e * q);
        }
        out[i] = letters[k as usize];
    });
    out
}
