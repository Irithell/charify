//! OT06: U²-Net (small), which finds the subject of an image. Apache 2.0, in `assets/networks/U-2-Net-LICENSE.txt`.

use super::{
    Cores, Tensor,
    stored::{Stored, stored},
};
use crate::{
    Frame, Params, Result,
    filters::{clamp01, resize, resize_kernel},
    prep::Subject,
};
use std::time::Instant;

pub static NETWORK: Stored = stored!("u2netp", 3);

/// Side of the image that the network looks at, when `size` does not say: the one it learned with, and half of it in an
/// animation, where the time of each frame adds up.
const SIDE: usize = 320;
const MOVING_SIDE: usize = 160;

fn side(params: &Params, moves: bool) -> usize {
    match params.whole("subject", "size") {
        0 if moves => MOVING_SIDE,
        0 => SIDE,
        size => size,
    }
}

/// Returns how many frames are worth looking at together. One of 320 already keeps every core busy and takes 170 MB,
/// so smaller ones share that memory.
pub fn at_once(params: &Params, moves: bool) -> usize {
    (SIDE * SIDE / side(params, moves).pow(2)).max(1)
}

/// Finds the subject. The area is around it in a still image, and is the whole frame in an animation, which would jump.
pub fn subject(
    frame: &Frame,
    params: &Params,
    cores: usize,
    deadline: Option<Instant>,
) -> Result<Subject> {
    let (w, h) = frame.image.dimensions();
    let (w, h) = (w as usize, h as usize);
    let side = side(params, frame.ms > 0);
    let px = frame.image.as_raw();
    let small = [0, 1, 2].map(|k| {
        let channel: Vec<_> = px.chunks_exact(4).map(|p| p[k] as f32 / 255.0).collect();
        resize(&channel, w, h, side, side)
    });
    let top = small.iter().flatten().fold(1e-6f32, |a, &b| a.max(b));
    // the usual mean and deviation of photos, which the network learned with
    let usual = [(0.485, 0.229), (0.456, 0.224), (0.406, 0.225)];
    let input = Tensor {
        channels: 3,
        w: side,
        h: side,
        data: (small.iter().zip(usual))
            .flat_map(|(c, (mean, dev))| c.iter().map(move |v| (v / top - mean) / dev))
            .collect(),
    };
    let cores = Cores::take(cores);
    let found = NETWORK.get()?.run(input, cores.0, deadline)?.data;
    let (min, max) = found
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let [low, high] = ["low", "high"].map(|n| params.num("subject", n));
    let soft: Vec<_> = found
        .iter()
        .map(|&v| {
            let share = (v - min) as f64 / ((max - min) as f64 + 1e-6);
            clamp01((share - low) / (high - low).max(1e-6)) as f32
        })
        .collect();
    let mask = resize_kernel(&soft, [side, side, w, h], |x| (1.0 - x.abs()).max(0.0), 1.0);
    let whole = [0, 0, w, h];
    let area = if frame.ms > 0 {
        whole
    } else {
        around(&mask, w).unwrap_or(whole)
    };
    Ok(Subject { mask, area })
}

/// Returns the area of the points that are more subject than background, or `None` when it has no size.
fn around(mask: &[f32], w: usize) -> Option<[usize; 4]> {
    let mut ends: Option<[usize; 4]> = None;
    for (i, _) in mask.iter().enumerate().filter(|m| *m.1 > 0.5) {
        let (x, y) = (i % w, i / w);
        let [x0, y0, x1, y1] = ends.unwrap_or([x, y, x, y]);
        ends = Some([x0.min(x), y0.min(y), x1.max(x), y1.max(y)]);
    }
    let [x0, y0, x1, y1] = ends.filter(|e| e[2] > e[0] && e[3] > e[1])?;
    Some([x0, y0, x1 - x0 + 1, y1 - y0 + 1])
}
