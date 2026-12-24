//! CR: the image is in the two colors of each cell, so these methods do not exist without color.

use super::blocks::QUADRANTS;
use crate::{
    Cell,
    color::to_rgb,
    filters::*,
    prep::{Memory, Scene},
};

fn cell(char: char, fg: &Color, bg: &Color) -> Cell {
    Cell {
        char,
        fg: Some(to_rgb(fg)),
        bg: Some(to_rgb(bg)),
    }
}

/// Draws two pixels per cell, one above the other.
fn halves(s: &Scene, px: &[Color]) -> Vec<Cell> {
    (0..s.cols * s.rows)
        .map(|k| {
            let top = k / s.cols * 2 * s.cols + k % s.cols;
            cell('▀', &px[top], &px[top + s.cols])
        })
        .collect()
}

pub fn pixels(s: &Scene, _: &mut Memory) -> Vec<Cell> {
    halves(s, &s.colors(s.cols, s.rows * 2))
}

/// Splits the four quarters in the two color groups that differ least inside.
pub fn two_colors(s: &Scene, _: &mut Memory) -> Vec<Cell> {
    let w = s.cols * 2;
    let px = s.colors(w, s.rows * 2);
    (0..s.cols * s.rows)
        .map(|k| {
            let from = k / s.cols * 2 * w + k % s.cols * 2;
            let q = [px[from], px[from + 1], px[from + w], px[from + w + 1]];
            let (mut best, mut pick) = (f64::INFINITY, None);
            for (m, char) in QUADRANTS.into_iter().enumerate().skip(1) {
                let side = |on: bool| (0..4).filter(move |i| (m >> i & 1 == 1) == on);
                let mean = |on: bool| mean_color(side(on).map(|i| &q[i]));
                let a = mean(true).unwrap_or_default();
                let b = mean(false).unwrap_or(a);
                let far = |on: bool, c: &Color| side(on).map(|i| distance2(&q[i], c)).sum::<f64>();
                // a plain cell prefers the full block
                let e = far(true, &a) + far(false, &b) - if m == 15 { 1e-4 } else { 0.0 };
                if e < best {
                    (best, pick) = (e, Some(cell(char, &a, &b)));
                }
            }
            pick.expect("one of the 15 splits is always the best")
        })
        .collect()
}

/// Draws with the colors that best sum up the first frame.
pub fn palette(s: &Scene, m: &mut Memory) -> Vec<Cell> {
    let px = s.colors(s.cols, s.rows * 2);
    let lab: Vec<Color> = px.iter().map(oklab).collect();
    let k = s.whole("colors");
    let palette = m.palette.get_or_insert_with(|| {
        let label = kmeans(&lab, k).1;
        let group = |k: usize| {
            px.iter()
                .zip(&label)
                .filter(move |p| *p.1 == k)
                .map(|p| p.0)
        };
        (0..k).filter_map(|k| mean_color(group(k))).collect()
    });
    let palette_lab: Vec<Color> = palette.iter().map(oklab).collect();
    let near: Vec<Color> = lab
        .iter()
        .map(|c| palette[nearest(c, &palette_lab)])
        .collect();
    halves(s, &near)
}
