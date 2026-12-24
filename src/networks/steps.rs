//! What a network is made of. Each step reads earlier tensors and makes a new one.

use super::Tensor;
use crate::filters::Map;

/// Size and movement of a window over the image.
#[derive(Clone, Copy)]
pub struct Window {
    size: usize,
    stride: usize,
    pad: usize,
    dilation: usize,
}

/// What a convolution learned: a square of weights for each pair of channels, and a bias for each channel made.
pub struct Learned {
    out: usize,
    weights: Map,
    bias: Map,
}

pub enum Step {
    /// Convolution, with the channels split in groups.
    Conv(usize, Window, usize, Learned),
    /// Transposed convolution, which enlarges the image.
    Up(usize, Window, Learned),
    /// Every input with every output.
    Dense(usize, Learned),
    /// Largest value of each window. `true` keeps an incomplete window at the end.
    Pool(usize, Window, bool),
    /// The same function on each number.
    Each(usize, fn(f32) -> f32),
    Add([usize; 2]),
    /// Joins the channels of all the tensors.
    Cat(Vec<usize>),
    /// Bilinear resize to the width and height of the second tensor.
    Fit([usize; 2]),
    /// Sum of the channels.
    Sum(usize),
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

impl Step {
    /// Reads a line. `channels` has the number of channels of each tensor made so far, and gets the one of this step.
    pub fn read(
        line: &str,
        channels: &mut Vec<usize>,
        weights: &mut impl Iterator<Item = f32>,
    ) -> Self {
        let mut words = line.split(' ');
        let name = words.next().unwrap_or_default();
        let n: Vec<usize> = words
            .map(|w| w.parse().expect("steps only have whole numbers"))
            .collect();
        let from = n[0];
        let mut learned = |out: usize, each: usize| {
            let mut take = |count: usize| -> Map {
                let part: Map = weights.by_ref().take(count).collect();
                assert_eq!(part.len(), count, "the file has every weight");
                part
            };
            let (weights, bias) = (take(out * each), take(out));
            Learned { out, weights, bias }
        };
        let window = |size, stride, pad, dilation| Window {
            size,
            stride,
            pad,
            dilation,
        };
        let step = match name {
            "conv" => {
                let each = channels[from] / n[6] * n[2] * n[2];
                Self::Conv(
                    from,
                    window(n[2], n[3], n[4], n[5]),
                    n[6],
                    learned(n[1], each),
                )
            }
            "up" => {
                let each = channels[from] * n[2] * n[2];
                Self::Up(from, window(n[2], n[3], n[4], 1), learned(n[1], each))
            }
            "dense" => Self::Dense(from, learned(n[1], n[2])),
            "pool" => Self::Pool(from, window(n[1], n[2], n[3], 1), n[4] == 1),
            "relu" => Self::Each(from, |x| x.max(0.0)),
            "smish" => Self::Each(from, |x| x * sigmoid(x).ln_1p().tanh()),
            "sigmoid" => Self::Each(from, sigmoid),
            "half" => Self::Each(from, |x| x * 0.5),
            "add" => Self::Add([from, n[1]]),
            "cat" => Self::Cat(n.clone()),
            "fit" => Self::Fit([from, n[1]]),
            "sum" => Self::Sum(from),
            _ => panic!("unknown step {name}"),
        };
        channels.push(match &step {
            Self::Conv(.., l) | Self::Up(.., l) | Self::Dense(_, l) => l.out,
            Self::Cat(list) => list.iter().map(|&i| channels[i]).sum(),
            Self::Sum(_) => 1,
            _ => channels[from],
        });
        step
    }

    /// Returns the tensors that it reads.
    pub fn sources(&self) -> Vec<usize> {
        match self {
            Self::Conv(from, ..)
            | Self::Up(from, ..)
            | Self::Dense(from, _)
            | Self::Pool(from, ..)
            | Self::Each(from, _)
            | Self::Sum(from) => vec![*from],
            Self::Add(list) | Self::Fit(list) => list.to_vec(),
            Self::Cat(list) => list.clone(),
        }
    }
}

/// Runs a step over the tensors of [`Step::sources`], in the same order.
pub fn run(step: &Step, from: &[&Tensor], cores: usize) -> Tensor {
    let a = from[0];
    let same_size = |channels, data| Tensor {
        channels,
        data,
        ..*a
    };
    match step {
        Step::Conv(_, window, groups, learned) => conv(a, *window, *groups, learned, cores),
        Step::Up(_, window, learned) => up(a, *window, learned, cores),
        Step::Dense(_, learned) => Tensor {
            channels: learned.out,
            w: 1,
            h: 1,
            data: (learned.weights.chunks_exact(a.data.len()))
                .zip(&learned.bias)
                .map(|(row, bias)| bias + dot(row, &a.data))
                .collect(),
        },
        Step::Pool(_, window, ceil) => pool(a, *window, *ceil),
        Step::Each(_, f) => {
            let mut data = a.data.clone();
            // a curve costs about as much as 20 products
            split(&mut data, a.w, 20 * a.w, cores, |_, row| {
                row.iter_mut().for_each(|v| *v = f(*v));
            });
            same_size(a.channels, data)
        }
        Step::Add(_) => {
            let pairs = a.data.iter().zip(&from[1].data);
            same_size(a.channels, pairs.map(|(x, y)| x + y).collect())
        }
        Step::Cat(_) => same_size(
            from.iter().map(|t| t.channels).sum(),
            from.iter().flat_map(|t| &t.data).copied().collect(),
        ),
        Step::Fit(_) => fit(a, from[1].w, from[1].h),
        Step::Sum(_) => {
            let mut sum = vec![0.0; a.w * a.h];
            for channel in a.data.chunks_exact(a.w * a.h) {
                add_scaled(&mut sum, channel, 1.0);
            }
            same_size(1, sum)
        }
    }
}

/// Multiplies in 8 lanes, so the compiler can use wide instructions.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (x, y) = (a.chunks_exact(8), b.chunks_exact(8));
    let rest: f32 = (x.remainder().iter().zip(y.remainder()))
        .map(|(p, q)| p * q)
        .sum();
    let mut lanes = [0.0; 8];
    for (p, q) in x.zip(y) {
        for i in 0..8 {
            lanes[i] += p[i] * q[i];
        }
    }
    rest + lanes.iter().sum::<f32>()
}

fn add_scaled(out: &mut [f32], a: &[f32], by: f32) {
    for (o, v) in out.iter_mut().zip(a) {
        *o += v * by;
    }
}

/// Fills pieces of `size` numbers, each one with the work of `products`, on several cores.
fn split(
    out: &mut [f32],
    size: usize,
    products: usize,
    cores: usize,
    fill: impl Fn(usize, &mut [f32]) + Sync,
) {
    let pieces = out.len() / size;
    // below about 2 million products, starting a thread costs more than it saves
    let parts = (pieces * products / 2_000_000).clamp(1, cores);
    let each = pieces.div_ceil(parts);
    let fill_all = |first: usize, part: &mut [f32]| {
        for (i, piece) in part.chunks_exact_mut(size).enumerate() {
            fill(first + i, piece);
        }
    };
    if parts == 1 {
        return fill_all(0, out);
    }
    std::thread::scope(|s| {
        for (i, part) in out.chunks_mut(each * size).enumerate() {
            let fill_all = &fill_all;
            s.spawn(move || fill_all(i * each, part));
        }
    });
}

/// Surrounds each channel with zeros.
fn padded(a: &Tensor, pad: usize) -> Tensor {
    let (w, h) = (a.w + pad * 2, a.h + pad * 2);
    let mut data = vec![0.0; a.channels * w * h];
    for (i, row) in a.data.chunks_exact(a.w).enumerate() {
        let start = (i / a.h * h + i % a.h + pad) * w + pad;
        data[start..start + a.w].copy_from_slice(row);
    }
    let channels = a.channels;
    Tensor {
        channels,
        w,
        h,
        data,
    }
}

fn conv(a: &Tensor, k: Window, groups: usize, learned: &Learned, cores: usize) -> Tensor {
    let reach = k.dilation * (k.size - 1) + 1;
    let a = padded(a, k.pad);
    let (w, h) = ((a.w - reach) / k.stride + 1, (a.h - reach) / k.stride + 1);
    let inputs = a.channels / groups;
    let square = k.size * k.size;
    let fill = |channel: usize, out: &mut [f32]| {
        out.fill(learned.bias[channel]);
        let first = channel / (learned.out / groups) * inputs;
        let kernels = learned.weights[channel * inputs * square..].chunks_exact(square);
        let kernels = kernels.take(inputs).enumerate();
        if (k.size, k.stride) == (3, 1) {
            // Some rows at once, borders included, over all inputs: long enough for the wide instructions, and short
            // enough for the fastest memory.
            let rows = (1024 / a.w).clamp(1, h);
            let mut sum = vec![0.0; rows * a.w];
            for (at, out) in out.chunks_mut(rows * w).enumerate() {
                let sum = &mut sum[..out.len() / w * a.w - (a.w - w)];
                sum.fill(learned.bias[channel]);
                for (i, kernel) in kernels.clone() {
                    let from = &a.data[((first + i) * a.h + at * rows) * a.w..];
                    let row = |r: usize| &from[r * k.dilation * a.w..];
                    add_three_rows(sum, [0, 1, 2].map(row), kernel, k.dilation);
                }
                for (out, sum) in out.chunks_exact_mut(w).zip(sum.chunks(a.w)) {
                    out.copy_from_slice(&sum[..w]);
                }
            }
            return;
        }
        for (y, out) in out.chunks_exact_mut(w).enumerate() {
            for (i, kernel) in kernels.clone() {
                for (j, weight) in kernel.iter().enumerate() {
                    let (r, c) = (j / k.size * k.dilation, j % k.size * k.dilation);
                    let from = &a.data[((first + i) * a.h + y * k.stride + r) * a.w + c..];
                    for (o, v) in out.iter_mut().zip(from.iter().step_by(k.stride)) {
                        *o += v * weight;
                    }
                }
            }
        }
    };
    let mut data = vec![0.0; learned.out * w * h];
    split(&mut data, w * h, inputs * square * w * h, cores, fill);
    let channels = learned.out;
    Tensor {
        channels,
        w,
        h,
        data,
    }
}

/// Adds a 3×3 kernel, whose points are `gap` pixels apart, to a whole row.
fn add_three_rows(out: &mut [f32], rows: [&[f32]; 3], k: &[f32], gap: usize) {
    let w = out.len();
    let at = |r: usize, c: usize| &rows[r][c * gap..][..w];
    let (a, b, c) = (at(0, 0), at(0, 1), at(0, 2));
    let (d, e, f) = (at(1, 0), at(1, 1), at(1, 2));
    let (g, h, i) = (at(2, 0), at(2, 1), at(2, 2));
    let k: &[f32; 9] = k.try_into().expect("the kernel is 3×3");
    for x in 0..w {
        out[x] += k[0] * a[x]
            + k[1] * b[x]
            + k[2] * c[x]
            + k[3] * d[x]
            + k[4] * e[x]
            + k[5] * f[x]
            + k[6] * g[x]
            + k[7] * h[x]
            + k[8] * i[x];
    }
}

fn up(a: &Tensor, k: Window, learned: &Learned, cores: usize) -> Tensor {
    let side = |n: usize| (n - 1) * k.stride + k.size - 2 * k.pad;
    let (w, h, square) = (side(a.w), side(a.h), k.size * k.size);
    let fill = |channel: usize, out: &mut [f32]| {
        // the border of `pad` pixels is cut off at the end
        let wide = w + 2 * k.pad;
        let mut sum = vec![learned.bias[channel]; wide * (h + 2 * k.pad)];
        for i in 0..a.channels {
            let kernel = &learned.weights[(i * learned.out + channel) * square..][..square];
            for (y, row) in a.data[i * a.w * a.h..]
                .chunks_exact(a.w)
                .take(a.h)
                .enumerate()
            {
                for (j, weight) in kernel.iter().enumerate() {
                    let start = (y * k.stride + j / k.size) * wide + j % k.size;
                    for (o, v) in sum[start..].iter_mut().step_by(k.stride).zip(row) {
                        *o += v * weight;
                    }
                }
            }
        }
        for (y, out) in out.chunks_exact_mut(w).enumerate() {
            out.copy_from_slice(&sum[(y + k.pad) * wide + k.pad..][..w]);
        }
    };
    let mut data = vec![0.0; learned.out * w * h];
    split(&mut data, w * h, a.data.len() * square, cores, fill);
    let channels = learned.out;
    Tensor {
        channels,
        w,
        h,
        data,
    }
}

fn pool(a: &Tensor, k: Window, ceil: bool) -> Tensor {
    let side = |n: usize| {
        let room = n + 2 * k.pad - k.size;
        1 + if ceil {
            room.div_ceil(k.stride)
        } else {
            room / k.stride
        }
    };
    let (w, h) = (side(a.w), side(a.h));
    let range = |i: usize, most: usize| {
        let start = i * k.stride;
        start.saturating_sub(k.pad)..(start + k.size - k.pad).min(most)
    };
    let mut data = Vec::with_capacity(a.channels * w * h);
    let larger = |a: f32, b: f32| if b > a { b } else { a };
    let mut tall = vec![0.0; a.w];
    for channel in a.data.chunks_exact(a.w * a.h) {
        for y in 0..h {
            tall.fill(f32::NEG_INFINITY);
            for y in range(y, a.h) {
                for (t, v) in tall.iter_mut().zip(&channel[y * a.w..]) {
                    *t = larger(*t, *v);
                }
            }
            let widest = |x| tall[range(x, a.w)].iter().copied().fold(f32::MIN, larger);
            data.extend((0..w).map(widest));
        }
    }
    Tensor { w, h, data, ..*a }
}

fn fit(a: &Tensor, w: usize, h: usize) -> Tensor {
    // each output point reads two input points, by distance between centers
    let axis = |n: usize, m: usize| -> Vec<(usize, usize, f32)> {
        let place = |i| ((i as f32 + 0.5) * n as f32 / m as f32 - 0.5).clamp(0.0, n as f32 - 1.0);
        let taps = (0..m).map(place).map(|p| (p as usize, p.fract()));
        taps.map(|(i, part)| (i, (i + 1).min(n - 1), part))
            .collect()
    };
    let (xs, ys) = (axis(a.w, w), axis(a.h, h));
    let mut data = Vec::with_capacity(a.channels * w * h);
    for channel in a.data.chunks_exact(a.w * a.h) {
        for &(y0, y1, v) in &ys {
            let (top, low) = (&channel[y0 * a.w..][..a.w], &channel[y1 * a.w..][..a.w]);
            data.extend(xs.iter().map(|&(x0, x1, u)| {
                let row = |r: &[f32]| r[x0] + (r[x1] - r[x0]) * u;
                row(top) + (row(low) - row(top)) * v
            }));
        }
    }
    Tensor { w, h, data, ..*a }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(channels: usize, w: usize, h: usize) -> Tensor {
        let data = (0..channels * w * h)
            .map(|i| (i * 7 % 11) as f32 - 4.0)
            .collect();
        Tensor {
            channels,
            w,
            h,
            data,
        }
    }

    fn step(line: &str, inputs: usize) -> Step {
        let mut weights = (0..).map(|i| (i % 5) as f32 - 2.0);
        Step::read(line, &mut vec![inputs, inputs], &mut weights)
    }

    /// The definition, one product at a time.
    fn slow_conv(a: &Tensor, line: [usize; 6], weights: &[f32], bias: &[f32]) -> Tensor {
        let [out, size, stride, pad, dilation, groups] = line;
        let side = |n: usize| (n + 2 * pad - dilation * (size - 1) - 1) / stride + 1;
        let (w, h, inputs) = (side(a.w), side(a.h), a.channels / groups);
        let mut data = Vec::new();
        for o in 0..out {
            for (y, x) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
                let mut sum = bias[o];
                for i in 0..inputs {
                    for (r, c) in (0..size).flat_map(|r| (0..size).map(move |c| (r, c))) {
                        let from = o / (out / groups) * inputs + i;
                        let at = |v: usize, k: usize| (v * stride + k * dilation).wrapping_sub(pad);
                        let (y, x) = (at(y, r), at(x, c));
                        if y < a.h && x < a.w {
                            sum += a.data[(from * a.h + y) * a.w + x]
                                * weights[((o * inputs + i) * size + r) * size + c];
                        }
                    }
                }
                data.push(sum);
            }
        }
        Tensor {
            channels: out,
            w,
            h,
            data,
        }
    }

    #[test]
    fn convolutions_follow_the_definition() {
        for (inputs, line) in [
            (3, [4, 3, 1, 1, 1, 1]),
            (3, [4, 3, 1, 2, 2, 1]),
            (3, [4, 3, 2, 1, 1, 1]),
            (3, [2, 1, 2, 0, 1, 1]),
            (3, [2, 1, 1, 0, 1, 1]),
            (6, [6, 3, 1, 1, 1, 3]),
            (6, [6, 3, 1, 1, 1, 6]),
        ] {
            let a = image(inputs, 9, 7);
            let text = line.map(|n| n.to_string()).join(" ");
            let made = step(&format!("conv 0 {text}"), inputs);
            let Step::Conv(.., learned) = &made else {
                panic!("not a convolution")
            };
            let want = slow_conv(&a, line, &learned.weights, &learned.bias);
            assert_eq!(run(&made, &[&a], 4), want, "{line:?}");
        }
    }

    #[test]
    fn enlarging_undoes_the_steps_of_a_convolution() {
        // for the same weights, <conv(a), b> = <a, up(b)>
        let (a, b) = (image(2, 8, 6), image(3, 4, 3));
        let kernel: Map = (0..96).map(|i| (i % 5) as f32 - 2.0).collect();
        let learned = |out| Learned {
            out,
            weights: kernel.clone(),
            bias: vec![0.0; out],
        };
        let window = Window {
            size: 4,
            stride: 2,
            pad: 1,
            dilation: 1,
        };
        let down = run(&Step::Conv(0, window, 1, learned(3)), &[&a], 1);
        let raised = run(&Step::Up(0, window, learned(2)), &[&b], 1);
        assert_eq!((raised.w, raised.h), (a.w, a.h));
        assert_eq!(dot(&down.data, &b.data), dot(&a.data, &raised.data));
    }

    #[test]
    fn small_steps() {
        let a = Tensor {
            channels: 1,
            w: 3,
            h: 1,
            data: vec![1.0, 5.0, 2.0],
        };
        let tall = Tensor {
            channels: 1,
            w: 3,
            h: 2,
            data: vec![1.0, 5.0, 2.0, 3.0, 4.0, 9.0],
        };
        let made = |line: &str, from: &[&Tensor]| run(&step(line, 1), from, 1).data;
        assert_eq!(made("pool 0 2 2 0 1", &[&tall]), [5.0, 9.0]);
        assert_eq!(made("pool 0 2 2 0 0", &[&tall]), [5.0]);
        assert_eq!(made("add 0 1", &[&a, &a]), [2.0, 10.0, 4.0]);
        assert_eq!(made("cat 0 1", &[&a, &a]).len(), 6);
        assert_eq!(made("dense 0 1 3", &[&a]), [1.0 - 2.0 - 5.0]);
        let wide = Tensor {
            channels: 1,
            w: 6,
            h: 1,
            data: vec![0.0; 6],
        };
        assert_eq!(
            made("fit 0 1", &[&a, &wide]),
            [1.0, 2.0, 4.0, 4.25, 2.75, 2.0]
        );
        let two = Tensor {
            channels: 2,
            w: 1,
            h: 1,
            data: vec![3.0, 4.0],
        };
        assert_eq!(run(&step("sum 0", 2), &[&two], 1).data, [7.0]);
    }
}
