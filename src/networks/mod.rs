//! The three neural networks, run by the program itself on the processor.
//!
//! A file in `assets/networks` has one step per line, then the weights.

pub mod deepaa;
mod steps;
mod stored;
pub mod teed;
pub mod u2net;

use crate::{Crop, Error, Options, Result, filters::Map, find, source::check_time};
use std::{
    sync::atomic::{AtomicUsize, Ordering::SeqCst},
    time::Instant,
};
use steps::{Step, run};
pub use stored::{INSTALL_NETWORKS, missing_networks, networks_dir};

/// Numbers by channel, row, and column.
#[derive(Clone, Debug, PartialEq)]
pub struct Tensor {
    pub channels: usize,
    pub w: usize,
    pub h: usize,
    pub data: Map,
}

pub struct Network {
    steps: Vec<Step>,
    /// Last step that reads each tensor, to free its memory.
    last_use: Vec<usize>,
}

/// Fails if the drawing needs a network that this computer does not have.
pub fn check(options: &Options) -> Result<()> {
    if options.crop == Crop::Subject {
        u2net::NETWORK.get()?;
    }
    match find(&options.algo)?.name {
        "teed" => teed::NETWORK.get().map(|_| ()),
        "deepaa" => deepaa::NETWORK.get().map(|_| ()),
        _ => Ok(()),
    }
}

pub fn all_cores() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// Conversions that are running a network now. They share the cores.
static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// Cores for one conversion, given back when dropped.
struct Cores(usize);

impl Cores {
    /// Takes an equal share, and no more than `most`.
    fn take(most: usize) -> Self {
        Self((all_cores() / (RUNNING.fetch_add(1, SeqCst) + 1)).clamp(1, most.max(1)))
    }
}

impl Drop for Cores {
    fn drop(&mut self) {
        RUNNING.fetch_sub(1, SeqCst);
    }
}

impl Network {
    /// Reads a file of `assets/networks`. `Stored` only gives the exact files, so a bad one is a bug.
    ///
    /// `inputs` is the number of channels of the input.
    fn read(file: &[u8], inputs: usize) -> Self {
        let end = file.windows(2).position(|w| w == b"\n\n");
        let end = end.expect("an empty line ends the steps");
        let text = std::str::from_utf8(&file[..end]).expect("the steps are text");
        let number = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let mut weights = file[end + 2..].chunks_exact(4).map(number);
        let mut channels = vec![inputs];
        let steps: Vec<_> = text
            .lines()
            .map(|line| Step::read(line, &mut channels, &mut weights))
            .collect();
        assert!(weights.next().is_none(), "every weight belongs to a step");
        let mut last_use = vec![0; steps.len() + 1];
        for (i, step) in steps.iter().enumerate() {
            for from in step.sources() {
                last_use[from] = i;
            }
        }
        Self { steps, last_use }
    }

    /// Returns the last tensor. It fails if `deadline` passes first.
    fn run(&self, input: Tensor, cores: usize, deadline: Option<Instant>) -> Result<Tensor> {
        let mut made = vec![Some(input)];
        for (i, step) in self.steps.iter().enumerate() {
            check_time(deadline)?;
            let from: Vec<_> = step
                .sources()
                .iter()
                .map(|&s| made[s].as_ref().expect("a tensor lives until its last use"))
                .collect();
            let next = run(step, &from, cores);
            for s in step.sources() {
                if self.last_use[s] == i {
                    made[s] = None;
                }
            }
            made.push(Some(next));
        }
        Ok(made.pop().flatten().expect("the last step made a tensor"))
    }
}

/// Splits `0..count` between threads and returns the results in order. The first failure wins.
pub fn in_parallel<T: Send>(
    count: usize,
    cores: usize,
    f: impl Fn(usize) -> Result<T> + Sync,
) -> Result<Vec<T>> {
    if cores.min(count) <= 1 {
        return (0..count).map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let work = || -> std::result::Result<Vec<(usize, T)>, Error> {
        let mut out = Vec::new();
        loop {
            let i = next.fetch_add(1, SeqCst);
            if i >= count {
                return Ok(out);
            }
            out.push((i, f(i)?));
        }
    };
    let mut all = std::thread::scope(|s| {
        let threads: Vec<_> = (0..cores.min(count)).map(|_| s.spawn(work)).collect();
        let mut all = Vec::with_capacity(count);
        for thread in threads {
            let part = thread
                .join()
                .unwrap_or_else(|e| std::panic::resume_unwind(e));
            all.extend(part?);
        }
        Ok::<_, Error>(all)
    })?;
    all.sort_by_key(|p| p.0);
    Ok(all.into_iter().map(|p| p.1).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `testdata.json` has the answers of ONNX Runtime to the same models.
    #[test]
    fn answers_match_onnx_runtime() {
        let page: serde_json::Value = serde_json::from_str(include_str!("testdata.json")).unwrap();
        for (name, net, channels, w, h, step, most) in [
            (
                "deepaa",
                deepaa::NETWORK.get().unwrap(),
                1,
                64,
                64,
                1,
                0.0001,
            ),
            ("teed", teed::NETWORK.get().unwrap(), 3, 64, 48, 7, 0.0001),
            (
                "u2netp",
                u2net::NETWORK.get().unwrap(),
                3,
                320,
                320,
                401,
                0.0001,
            ),
        ] {
            let pixel = |i: usize| {
                let (c, r, k) = (i % w, i / w % h, i / w / h);
                let v = (((c * c + r * 3 * (k + 1)) >> 4) % 97) as f32 / 97.0;
                match name {
                    "teed" => v * 255.0 - 110.0,
                    "deepaa" => (v > 0.2) as u8 as f32,
                    _ => (v - 0.45) * 4.0,
                }
            };
            let input = Tensor {
                channels,
                w,
                h,
                data: (0..channels * w * h).map(pixel).collect(),
            };
            let one = net.run(input.clone(), 1, None).unwrap();
            assert_eq!(
                one,
                net.run(input, 4, None).unwrap(),
                "{name}: by core count"
            );
            let want = page[name].as_array().unwrap();
            let got: Vec<_> = one.data.iter().step_by(step).collect();
            assert_eq!(got.len(), want.len(), "{name}");
            let far = (got.iter().zip(want))
                .map(|(g, w)| (**g as f64 - w.as_f64().unwrap()).abs())
                .fold(0.0, f64::max);
            println!("{name}: up to {far:.6} apart");
            assert!(far < most, "{name}: {far}");
        }
    }

    #[test]
    fn a_passed_deadline_stops_a_network() {
        let net = Network::read(b"relu 0\n\n", 1);
        let input = || Tensor {
            channels: 1,
            w: 2,
            h: 1,
            data: vec![-1.0, 2.0],
        };
        assert_eq!(net.run(input(), 1, None).unwrap().data, [0.0, 2.0]);
        assert!(net.run(input(), 1, Some(past())).is_err());
    }

    /// Some clocks do not move between two readings.
    fn past() -> Instant {
        Instant::now() - std::time::Duration::from_millis(1)
    }

    #[test]
    fn parallel_results_keep_their_order() {
        assert_eq!(in_parallel(9, 4, |i| Ok(i * 2)).unwrap()[8], 16);
        assert!(in_parallel(9, 4, |i| check_time((i == 5).then(past))).is_err());
    }
}
