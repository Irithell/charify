//! Color of each cell, and the reduction to the colors a terminal has.

use crate::{
    filters::{Color, clamp01, gamma, linear, mean_color, nearest, oklab, round},
    prep::Scene,
};
use std::sync::LazyLock;

pub type Rgb = [u8; 3];

pub fn to_rgb(c: &Color) -> Rgb {
    c.map(|v| round(clamp01(v) * 255.0) as u8)
}

/// CR02: returns the mean of each whole cell.
pub fn average(s: &Scene) -> Vec<Color> {
    s.colors(s.cols, s.rows)
}

/// CR08: returns the mean under the lit dots of each cell, or of the whole cell when none is lit.
pub fn of_dots(s: &Scene, dots: &[bool]) -> Vec<Color> {
    let w = s.cols * 2;
    let px = s.colors(w, s.rows * 4);
    let mut out = average(s);
    for (k, c) in out.iter_mut().enumerate() {
        let from = k / s.cols * 4 * w + k % s.cols * 2;
        let lit = (0..8)
            .map(|i| from + i / 2 * w + i % 2)
            .filter(|&j| dots[j]);
        if let Some(mean) = mean_color(lit.map(|j| &px[j])) {
            *c = mean;
        }
    }
    out
}

/// Divides the light of a color by the lit share of its cell, because a partly lit cell looks darker. It stops at the
/// strongest channel, so the hue stays.
pub fn brighten(c: &Color, share: f64) -> Color {
    if share <= 0.0 || share >= 1.0 {
        return *c;
    }
    let light = c.map(|v| linear(clamp01(v)));
    let top = light.iter().fold(1e-4, |a: f64, &b| a.max(b));
    let gain = (1.0 / share).min(1.0 / top);
    light.map(|v| gamma(v * gain))
}

/// Usual values of the first 16 colors. Each theme changes them.
const BASIC: [Rgb; 16] = [
    [0, 0, 0],
    [205, 0, 0],
    [0, 205, 0],
    [205, 205, 0],
    [0, 0, 238],
    [205, 0, 205],
    [0, 205, 205],
    [229, 229, 229],
    [127, 127, 127],
    [255, 0, 0],
    [0, 255, 0],
    [255, 255, 0],
    [92, 92, 255],
    [255, 0, 255],
    [0, 255, 255],
    [255, 255, 255],
];

fn lab(c: Rgb) -> Color {
    oklab(&c.map(|v| v as f64 / 255.0))
}

pub fn to_16(c: Rgb) -> u8 {
    static LAB: LazyLock<Vec<Color>> = LazyLock::new(|| BASIC.map(lab).to_vec());
    nearest(&lab(c), &LAB) as u8
}

/// Returns the closest of the 240 fixed colors. The first 16 are left out because they change with the theme.
pub fn to_256(c: Rgb) -> u8 {
    static LAB: LazyLock<Vec<Color>> = LazyLock::new(|| {
        let level = |i: usize| if i == 0 { 0 } else { 55 + 40 * i as u8 };
        let cube = (0..216).map(|i| [level(i / 36), level(i / 6 % 6), level(i % 6)]);
        let grays = (0..24).map(|i| [8 + 10 * i as u8; 3]);
        cube.chain(grays).map(lab).collect()
    });
    16 + nearest(&lab(c), &LAB) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_colors_keep_their_number() {
        assert_eq!(to_256([255, 0, 0]), 196);
        assert_eq!(to_256([0, 0, 0]), 16);
        assert_eq!(to_256([8, 8, 8]), 232);
        assert_eq!(to_16([255, 255, 255]), 15);
    }

    #[test]
    fn brightening_keeps_the_hue_and_never_overflows() {
        assert_eq!(to_rgb(&brighten(&[1.0, 0.5, 0.0], 0.125)), [255, 128, 0]);
        let dark = brighten(&[0.2, 0.1, 0.1], 0.5);
        assert!((linear(dark[0]) / linear(0.2) - 2.0).abs() < 1e-9);
        assert!((linear(dark[0]) / linear(dark[1]) - linear(0.2) / linear(0.1)).abs() < 1e-9);
    }
}
