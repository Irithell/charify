//! OT07: TEED, which draws outlines as people would. MIT, in `assets/networks/TEED-LICENSE.txt`.

use super::{
    Cores, Tensor,
    stored::{Stored, stored},
};
use crate::{
    Result,
    filters::{clamp01, map, percentile, resize, round},
    prep::{Memory, Scene},
};

pub static NETWORK: Stored = stored!("teed", 3);

pub fn outline(s: &Scene, memory: &mut Memory) -> Result<Vec<bool>> {
    let (cols, rows) = (s.cols * 2, s.rows * 4);
    let scale = s.num("size") / cols.max(rows) as f64;
    // the network halves the image three times
    let side = |n: usize| (round(n as f64 * scale / 8.0) as usize * 8).max(8);
    let (w, h) = (side(cols), side(rows));
    let rgb = s.color_maps(w, h);
    // blue first, and the usual mean of photos, as the network learned with
    let order = [(2, 104.007), (1, 116.669), (0, 122.679)];
    let input = Tensor {
        channels: 3,
        w,
        h,
        data: (order.iter())
            .flat_map(|&(k, mean)| rgb[k].iter().map(move |v| v * 255.0 - mean))
            .collect(),
    };
    let cores = Cores::take(memory.cores);
    let edges = NETWORK.get()?.run(input, cores.0, memory.deadline)?.data;
    // without an edge the network answers about 0.44, not 0
    let floor = percentile(&edges, s.num("floor"));
    let edges = map(&edges, |v| clamp01((v - floor) / (1.0 - floor)));
    let dots = resize(&edges, w, h, cols, rows);
    let cut = percentile(&dots, s.num("high")).max(0.05) * s.cut;
    Ok(dots.iter().map(|&v| (v as f64 > cut) != s.invert).collect())
}
