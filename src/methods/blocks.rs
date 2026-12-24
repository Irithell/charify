//! BL: solid blocks.

use super::{
    dither::{atkinson_dots, otsu_cut, threshold},
    glyphs::{Candidate, Sample, best_match},
};
use crate::{
    filters::*,
    prep::{Memory, Scene},
};
use std::{collections::HashMap, sync::LazyLock};

/// Bit 0 is the top left quarter, then row by row.
pub const QUADRANTS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

/// Returns one character per cell, from the bits of its dots: bit 0 is the top left one, then row by row.
fn by_bits(
    s: &Scene,
    dots: &[bool],
    cw: usize,
    ch: usize,
    char: impl Fn(usize) -> char,
) -> Vec<char> {
    let w = s.cols * cw;
    (0..s.cols * s.rows)
        .map(|k| {
            let from = k / s.cols * ch * w + k % s.cols * cw;
            let bit = |i: usize| (dots[from + i / cw * w + i % cw] as usize) << i;
            char((0..cw * ch).map(bit).sum())
        })
        .collect()
}

pub fn quadrants(s: &Scene, _: &mut Memory) -> Vec<char> {
    by_bits(s, &atkinson_dots(s, 2, 2), 2, 2, |b| QUADRANTS[b])
}

pub fn quadrants_otsu(s: &Scene, m: &mut Memory) -> Vec<char> {
    let a = s.tone(2, 2);
    let cut = otsu_cut(&a, m) + s.num("offset");
    by_bits(s, &threshold(&a, cut), 2, 2, |b| QUADRANTS[b])
}

pub fn half_block(s: &Scene, _: &mut Memory) -> Vec<char> {
    by_bits(s, &atkinson_dots(s, 1, 2), 1, 2, |b| {
        [' ', '▀', '▄', '█'][b]
    })
}

/// Returns the character of each brightness step.
pub fn ramp(s: &Scene, chars: &[char]) -> Vec<char> {
    let step = |&v: &f32| ((v as f64 * chars.len() as f64) as usize).min(chars.len() - 1);
    s.tone(1, 1).iter().map(|v| chars[step(v)]).collect()
}

fn char_at(code: u32) -> char {
    char::from_u32(code).expect("only fixed Unicode ranges are used")
}

fn sextant(b: usize) -> char {
    match b {
        0 => ' ',
        21 => '▌',
        42 => '▐',
        63 => '█',
        _ => char_at(0x1FB00 + b as u32 - 1 - (b > 21) as u32 - (b > 42) as u32),
    }
}

/// 26 of the 2×4 patterns were already in Unicode; the other 230 follow in order from U+1CD00.
static OCTANTS: LazyLock<Vec<char>> = LazyLock::new(|| {
    let mut old = vec![None; 256];
    let known = [
        (0, 0x20),
        (255, 0x2588),
        (1, 0x1CEA8),
        (2, 0x1CEAB),
        (64, 0x1CEA3),
        (128, 0x1CEA0),
        (3, 0x1FB82),
        (192, 0x2582),
        (63, 0x1FB85),
        (252, 0x2586),
        (20, 0x1FBE6),
        (40, 0x1FBE7),
    ];
    for (b, code) in known {
        old[b] = Some(char_at(code));
    }
    for (q, char) in QUADRANTS.into_iter().enumerate().take(15).skip(1) {
        let quarters = [(1, 5), (2, 10), (4, 80), (8, 160)];
        let b: usize = quarters.iter().filter(|p| q & p.0 > 0).map(|p| p.1).sum();
        old[b] = Some(char);
    }
    let mut code = 0x1CD00;
    let fill = |c: Option<char>| {
        c.unwrap_or_else(|| {
            code += 1;
            char_at(code - 1)
        })
    };
    old.into_iter().map(fill).collect()
});

fn separated(b: usize) -> char {
    if b == 0 {
        ' '
    } else {
        char_at(0x1CE50 + b as u32)
    }
}

pub fn sextants(s: &Scene, _: &mut Memory) -> Vec<char> {
    by_bits(s, &atkinson_dots(s, 2, 3), 2, 3, sextant)
}

pub fn octants(s: &Scene, _: &mut Memory) -> Vec<char> {
    by_bits(s, &atkinson_dots(s, 2, 4), 2, 4, |b| OCTANTS[b])
}

pub fn separated_sextants(s: &Scene, _: &mut Memory) -> Vec<char> {
    by_bits(s, &atkinson_dots(s, 2, 3), 2, 3, separated)
}

struct Shape {
    char: char,
    /// 4×12 samples of the block
    small: Map,
}

/// Draws a block on 8×24 points; `f` gets x and y from 0 to 1.
fn shape(char: char, f: impl Fn(f64, f64) -> f64) -> Shape {
    let mask: Map = (0..192)
        .map(|i| f(((i % 8) as f64 + 0.5) / 8.0, ((i / 8) as f64 + 0.5) / 24.0) as f32)
        .collect();
    Shape {
        char,
        small: resize(&mask, 8, 24, 4, 12),
    }
}

const WEDGE_COUNT: usize = 44;

/// Returns the function that tells whether a point, from 0 to 1, is inside the wedge U+1FB3C plus `i`: a full corner
/// and the line that cuts it, in thirds of the height.
fn wedge(i: usize) -> impl Fn(f64, f64) -> bool {
    let point = |name: u8| match name {
        b'a' => (0.0, 0.0),
        b'b' => (0.0, 1.0 / 3.0),
        b'c' => (0.0, 2.0 / 3.0),
        b'd' => (0.0, 1.0),
        b'e' => (0.5, 0.0),
        b'f' => (0.5, 1.0),
        b'g' => (1.0, 0.0),
        b'h' => (1.0, 1.0 / 3.0),
        b'i' => (1.0, 2.0 / 3.0),
        _ => (1.0, 1.0),
    };
    let groups = [
        (b'd', "cf cj bf bj af"),
        (b'j', "be bg ce cg de ch fi di fh dh fg"),
        (b'd', "eh ah ei ai ej bi"),
        (b'g', "cf cj bf bj af"),
        (b'a', "be bg ce cg de ch fi di fh dh fg"),
        (b'g', "eh ah ei ai ej bi"),
    ];
    let mut cuts = groups
        .iter()
        .flat_map(|(corner, cuts)| cuts.split(' ').map(|c| (*corner, c.as_bytes())));
    let (corner, cut) = cuts.nth(i).expect("there are 44 wedges");
    let (a, b, k) = (point(cut[0]), point(cut[1]), point(corner));
    let side = move |x: f64, y: f64| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
    let sign = side(k.0, k.1).signum();
    move |x, y| side(x, y) * sign > 0.0
}

/// Quarters, then the wedges.
fn wedges() -> Vec<Shape> {
    let quarters = (0..16).map(|b| {
        shape(QUADRANTS[b], |x, y| {
            (b >> ((y > 0.5) as usize * 2 + (x > 0.5) as usize) & 1) as f64
        })
    });
    let slanted = (0..WEDGE_COUNT).map(|i| {
        let inside = wedge(i);
        shape(char_at(0x1FB3C + i as u32), |x, y| {
            inside(x, y) as u8 as f64
        })
    });
    quarters.chain(slanted).collect()
}

static WEDGES: LazyLock<Vec<Shape>> = LazyLock::new(wedges);

static MIXED: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    let mut out = wedges();
    for b in (1..63).filter(|b| ![21, 42].contains(b)) {
        out.push(shape(sextant(b), |x, y| {
            (b >> ((y * 3.0) as usize * 2 + (x > 0.5) as usize) & 1) as f64
        }));
    }
    let eighths = [1.0, 2.0, 3.0, 5.0, 6.0, 7.0].map(|n| n / 8.0);
    for (char, n) in "▁▂▃▅▆▇".chars().zip(eighths) {
        out.push(shape(char, |_, y| (y > 1.0 - n) as u8 as f64));
    }
    for (char, n) in "▏▎▍▋▊▉".chars().zip(eighths) {
        out.push(shape(char, |x, _| (x < n) as u8 as f64));
    }
    for (i, char) in ['░', '▒', '▓'].into_iter().enumerate() {
        out.push(shape(char, |_, _| (i + 1) as f64 / 4.0));
    }
    out
});

fn match_blocks(s: &Scene, set: &[Shape]) -> Vec<char> {
    let a = s.tone(4, 12);
    best_match(s, &a, 4, 12, set, |cell: &Sample<48>, g, best| {
        squares(&cell.ink, &g.small, 0.0, best)
    })
}

pub fn diagonal(s: &Scene, _: &mut Memory) -> Vec<char> {
    match_blocks(s, &WEDGES)
}

pub fn mixed(s: &Scene, _: &mut Memory) -> Vec<char> {
    match_blocks(s, &MIXED)
}

impl Candidate for Shape {
    fn char(&self) -> char {
        self.char
    }
}

/// Returns how much of the cell each block fills.
pub fn shares() -> impl Iterator<Item = (char, f64)> {
    let bits = |b: usize, n: f64| b.count_ones() as f64 / n;
    let shapes = MIXED.iter().map(|s| {
        let sum: f64 = s.small.iter().map(|&v| v as f64).sum();
        (s.char, sum / s.small.len() as f64)
    });
    shapes
        .chain((0..256).map(move |b| (OCTANTS[b], bits(b, 8.0))))
        .chain((1..64).map(move |b| (separated(b), bits(b, 6.0))))
        .chain([('░', 0.25), ('▒', 0.5), ('▓', 0.75)])
}

/// Returns whether the character is one of the blocks that [`mask`] draws.
pub fn is_block(char: char) -> bool {
    mask(char, 1, 1).is_some()
}

/// Returns how much of each pixel of a `w` by `h` cell a block covers, or `None` if it is not a block.
pub fn mask(char: char, w: usize, h: usize) -> Option<Map> {
    static BITS: LazyLock<HashMap<char, (usize, usize, usize, bool)>> = LazyLock::new(|| {
        let octants = (0..256).map(|b| (OCTANTS[b], (b, 2, 4, false)));
        let sextants = (0..64).map(|b| (sextant(b), (b, 2, 3, false)));
        let separated = (1..64).map(|b| (separated(b), (b, 2, 3, true)));
        let quadrants = QUADRANTS
            .into_iter()
            .enumerate()
            .map(|(b, c)| (c, (b, 2, 2, false)));
        octants
            .chain(sextants)
            .chain(separated)
            .chain(quadrants)
            .collect()
    });
    let pixels =
        |f: &dyn Fn(usize, usize) -> f32| Some((0..w * h).map(|i| f(i % w, i / w)).collect());
    if let Some(&(bits, cw, ch, gaps)) = BITS.get(&char) {
        // borders on whole pixels, so that neighbor cells meet
        let cut =
            |i: usize, n: usize, size: usize| (i as f64 * size as f64 / n as f64).round() as usize;
        let mut out = vec![0.0; w * h];
        for i in (0..cw * ch).filter(|i| bits >> i & 1 == 1) {
            let (x, y) = (i % cw, i / cw);
            let gap = if gaps { (w / 10).max(1) } else { 0 };
            for py in cut(y, ch, h)..cut(y + 1, ch, h).saturating_sub(gap) {
                for px in cut(x, cw, w)..cut(x + 1, cw, w).saturating_sub(gap) {
                    out[py * w + px] = 1.0;
                }
            }
        }
        return Some(out);
    }
    if let Some(i) = "▁▂▃▄▅▆▇".chars().position(|c| c == char) {
        let top = h - ((i + 1) as f64 * h as f64 / 8.0).round() as usize;
        return pixels(&|_, y| (y >= top) as u8 as f32);
    }
    if let Some(i) = "▉▊▋▌▍▎▏".chars().position(|c| c == char) {
        let right = ((7 - i) as f64 * w as f64 / 8.0).round() as usize;
        return pixels(&|x, _| (x < right) as u8 as f32);
    }
    if let Some(i) = "░▒▓".chars().position(|c| c == char) {
        return pixels(&|_, _| (i + 1) as f32 / 4.0);
    }
    let at = (char as usize)
        .checked_sub(0x1FB3C)
        .filter(|i| *i < WEDGE_COUNT)?;
    let inside = wedge(at);
    // sixteen samples per pixel, because the border is slanted
    pixels(&|x, y| {
        let hit = |k: &usize| {
            let (sx, sy) = ((k % 4) as f64 + 0.5, (k / 4) as f64 + 0.5);
            inside(
                (x as f64 + sx / 4.0) / w as f64,
                (y as f64 + sy / 4.0) / h as f64,
            )
        };
        (0..16).filter(hit).count() as f32 / 16.0
    })
}
