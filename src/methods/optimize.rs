//! OT: instead of a rule, they look for the dots that, seen from afar, are closest to the image.

use super::dither::{Dots, FLOYD, Flow, diffuse};
use crate::{
    filters::*,
    prep::{Memory, Scene},
};
use std::sync::LazyLock;

/// "Seen from afar" is a gaussian blur. This is that blur applied twice, on 13×13.
static NEAR: LazyLock<[f64; 169]> = LazyLock::new(|| {
    let k: [f64; 13] = std::array::from_fn(|i| {
        let d = i as f64 - 6.0;
        (-d * d / (4.0 * 1.05 * 1.05)).exp()
    });
    let t: f64 = k.iter().sum();
    std::array::from_fn(|i| (k[i / 13] * k[i % 13] / t / t) as f32 as f64)
});

struct Halftone {
    w: usize,
    h: usize,
    dots: Dots,
    /// Blurred difference between the dots and the goal.
    pull: Map,
    near: &'static [f64; 169],
}

impl Halftone {
    fn new(goal: &[f32], start: Dots, w: usize, h: usize) -> Self {
        let mut s = Self {
            w,
            h,
            pull: vec![0.0; w * h],
            near: &NEAR,
            dots: start,
        };
        for (i, &v) in goal.iter().enumerate() {
            s.spread(i, s.dots[i] as u8 as f64 - v as f64);
        }
        s
    }

    fn spread(&mut self, i: usize, v: f64) {
        let (x, y) = (i % self.w, i / self.w);
        let (x0, x1) = (x.saturating_sub(6), self.w.min(x + 7));
        for py in y.saturating_sub(6)..self.h.min(y + 7) {
            let near = &self.near[(py + 6 - y) * 13 + x0 + 6 - x..];
            for (p, q) in self.pull[py * self.w + x0..py * self.w + x1]
                .iter_mut()
                .zip(near)
            {
                *p = (*p as f64 + v * q) as f32;
            }
        }
    }

    /// Returns what the dot gains by changing: -1 or 1.
    fn step(&self, i: usize) -> f64 {
        if self.dots[i] { -1.0 } else { 1.0 }
    }

    fn flip(&mut self, i: usize) {
        let v = self.step(i);
        self.dots[i] = !self.dots[i];
        self.spread(i, v);
    }

    fn flip_cost(&self, i: usize) -> f64 {
        self.near[84] + 2.0 * self.step(i) * self.pull[i] as f64
    }

    /// Returns the cost of trading two neighbors.
    fn swap_cost(&self, i: usize, j: usize) -> f64 {
        let dx = (j % self.w + 6) - i % self.w;
        let dy = (j / self.w + 6) - i / self.w;
        2.0 * self.near[84] - 2.0 * self.near[dy * 13 + dx]
            + 2.0 * self.step(i) * (self.pull[i] as f64 - self.pull[j] as f64)
    }

    /// Returns the neighbors that are in the other state.
    fn different(&self, i: usize) -> impl Iterator<Item = usize> {
        let (x, y, w) = (i % self.w, i / self.w, self.w);
        (y.saturating_sub(1)..self.h.min(y + 2))
            .flat_map(move |py| (x.saturating_sub(1)..w.min(x + 2)).map(move |px| py * w + px))
            .filter(move |&j| self.dots[j] != self.dots[i])
    }
}

fn goal(s: &Scene) -> (Map, usize, usize) {
    let goal = map(&s.tone(2, 4), |v| clamp01(v + s.cut - 0.5));
    (goal, s.cols * 2, s.rows * 4)
}

fn search(goal: &[f32], w: usize, h: usize, rounds: usize) -> Dots {
    let flow = Flow {
        cut: 0.5,
        strength: 1.0,
        snake: true,
    };
    let start = diffuse(goal, w, h, FLOYD, flow);
    let mut s = Halftone::new(goal, start, w, h);
    for _ in 0..rounds {
        let mut moved = false;
        for i in 0..w * h {
            let (mut best, mut at) = (s.flip_cost(i), None);
            for j in s.different(i) {
                let e = s.swap_cost(i, j);
                if e < best {
                    (best, at) = (e, Some(j));
                }
            }
            if best < -1e-6 {
                s.flip(i);
                if let Some(j) = at {
                    s.flip(j);
                }
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    s.dots
}

pub fn direct_search(s: &Scene, _: &mut Memory) -> Dots {
    let (goal, w, h) = goal(s);
    search(&goal, w, h, s.whole("rounds"))
}

/// Returns the likeness of structure on a 7×7 window.
fn window_ssim(d: &[bool], g: &[f32], w: usize, h: usize, cx: usize, cy: usize) -> f64 {
    let (mut n, mut a, mut b, mut bb, mut ab) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for y in cy.saturating_sub(3)..h.min(cy + 4) {
        for x in cx.saturating_sub(3)..w.min(cx + 4) {
            let (p, q) = (d[y * w + x] as u8 as f64, g[y * w + x] as f64);
            n += 1.0;
            a += p;
            b += q;
            bb += q * q;
            ab += p * q;
        }
    }
    // dots are 0 or 1, so their squares add up to their sum
    let aa = a / n;
    let (a, b) = (a / n, b / n);
    let spread = (aa - a * a).max(0.0) * (bb / n - b * b).max(0.0);
    (ab / n - a * b + 0.008) / (spread.sqrt() + 0.008)
}

/// Trades neighbors looking for the right tone and the same structure as the original.
pub fn structure_search(s: &Scene, _: &mut Memory) -> Dots {
    let (goal, w, h) = goal(s);
    let [per_dot, weight, start_heat] = ["tries", "weight", "heat"].map(|n| s.num(n));
    let mut random = Random(s.whole("seed") as u32);
    let mut s = Halftone::new(&goal, search(&goal, w, h, 3), w, h);
    let n = w * h;
    let tries = (n * per_dot as usize).min(10_000 * per_dot as usize);
    let structure = |dots: &[bool], i: usize| {
        let (x, y) = (i % w, i / w);
        let (left, right) = (x.saturating_sub(3), (x + 3).min(w - 1));
        let (up, down) = (y.saturating_sub(3), (y + 3).min(h - 1));
        let places = [(x, y), (left, y), (right, y), (x, up), (x, down)];
        let one = |(x, y)| window_ssim(dots, &goal, w, h, x, y);
        -places.into_iter().map(one).sum::<f64>()
    };
    for k in 0..tries {
        let i = (random.next() * n as f64) as usize;
        let near: Vec<usize> = s.different(i).collect();
        if near.is_empty() {
            continue;
        }
        let j = near[(random.next() * near.len() as f64) as usize];
        let heat = start_heat * (1.0 - k as f64 / tries as f64);
        let tone = s.swap_cost(i, j);
        let before = structure(&s.dots, i);
        s.dots.swap(i, j);
        let gain = tone + weight * (structure(&s.dots, i) - before);
        s.dots.swap(i, j);
        if gain < 0.0 || random.next() < (-gain / (heat + 1e-6)).exp() {
            s.flip(i);
            s.flip(j);
        }
    }
    s.dots
}
