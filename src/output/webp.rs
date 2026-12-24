//! WebP without loss (VP8L), still and animated, as in RFC 9649.
//!
//! The library that reads WebP only shortens equal neighbors when it writes. A drawing repeats the same few shapes and
//! colors, so this one also looks for repeated areas and recent colors.

use image::RgbaImage;
use std::{cmp::Reverse, collections::BinaryHeap};

/// Bits of the number of recent colors kept.
const CACHE_BITS: u32 = 10;

/// Longest copy that the format accepts.
const LONGEST: usize = 4096;

/// Places looked at for each copy. More is slower and hardly smaller.
const TRIES: usize = 24;

/// Farthest copy that the format accepts, below the codes for near places.
const FARTHEST: usize = (1 << 20) - 120;

/// Symbols of each code: green with lengths and recent colors, red, blue, alpha, and distance.
const SYMBOLS: [usize; 5] = [256 + 24 + (1 << CACHE_BITS), 256, 256, 256, 40];

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    held: u64,
    count: u32,
}

impl Bits {
    fn put(&mut self, value: u32, size: u32) {
        self.held |= (value as u64) << self.count;
        self.count += size;
        while self.count >= 8 {
            self.bytes.push(self.held as u8);
            self.held >>= 8;
            self.count -= 8;
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.count > 0 {
            self.bytes.push(self.held as u8);
        }
        self.bytes
    }
}

enum Step {
    Color(u32),
    Recent(usize),
    Copy { length: usize, distance: usize },
}

/// Splits a length or distance in a symbol and its extra bits: symbol, value, and size.
fn split(v: usize) -> (usize, u32, u32) {
    let n = v - 1;
    if n < 4 {
        return (n, 0, 0);
    }
    let size = n.ilog2() - 1;
    (
        2 * n.ilog2() as usize + (n >> size & 1),
        n as u32 & ((1 << size) - 1),
        size,
    )
}

/// Returns the code of a distance. The nearest places in the image have short ones.
fn place(distance: usize, w: usize) -> usize {
    let near = [
        w,
        1,
        w + 1,
        w.wrapping_sub(1),
        2 * w,
        2,
        2 * w + 1,
        2 * w - 1,
    ];
    near.iter()
        .position(|&d| d == distance)
        .map_or(distance + 120, |i| i + 1)
}

/// Turns the pixels into colors, recent colors, and copies of what came before.
fn steps(px: &[u32], w: usize) -> Vec<Step> {
    const HASH: u32 = 16;
    let hash = |i: usize| {
        let mix = px[i].wrapping_mul(0x9E37_79B1)
            ^ px[i + 1].wrapping_mul(0x85EB_CA77)
            ^ px[i + 2].wrapping_mul(0xC2B2_AE3D);
        (mix >> (32 - HASH)) as usize
    };
    let mut last = vec![usize::MAX; 1 << HASH];
    let mut before = vec![usize::MAX; px.len()];
    // never equal to a pixel at the start, because the format begins with zeros
    let mut recent = vec![0u32; 1 << CACHE_BITS];
    let mut out = Vec::new();
    let mut i = 0;
    while i < px.len() {
        let most = LONGEST.min(px.len() - i);
        let (mut length, mut distance) = (0, 0);
        let mut consider = |from: usize| {
            // a longer copy must also match at the end of the best one
            if length < most && px[from + length] == px[i + length] {
                let n = (0..most).take_while(|&k| px[from + k] == px[i + k]).count();
                if n > length {
                    (length, distance) = (n, i - from);
                }
            }
            length
        };
        for d in [1, w] {
            if d <= i {
                consider(i - d);
            }
        }
        if most > 3 {
            let mut from = last[hash(i)];
            for _ in 0..TRIES {
                if from == usize::MAX || i - from > FARTHEST || consider(from) > 256 {
                    break;
                }
                from = before[from];
            }
        }
        let slot = |p: u32| (p.wrapping_mul(0x1E35_A7BD) >> (32 - CACHE_BITS)) as usize;
        // a copy from afar costs about as much as three recent colors
        let least = if distance == 1 || distance == w { 2 } else { 4 };
        let used = if length >= least {
            out.push(Step::Copy { length, distance });
            length
        } else if recent[slot(px[i])] == px[i] {
            out.push(Step::Recent(slot(px[i])));
            1
        } else {
            out.push(Step::Color(px[i]));
            1
        };
        for k in i..i + used {
            recent[slot(px[k])] = px[k];
            if k + 3 <= px.len() {
                let h = hash(k);
                before[k] = last[h];
                last[h] = k;
            }
        }
        i += used;
    }
    out
}

/// Returns the length of the code of each symbol, up to `limit` bits.
fn lengths(counts: &[u32], limit: u32) -> Vec<u32> {
    let mut counts = counts.to_vec();
    loop {
        let mut heap: BinaryHeap<_> = (0..counts.len())
            .filter(|&i| counts[i] > 0)
            .map(|i| Reverse((counts[i] as u64, i)))
            .collect();
        let mut parent = vec![0; counts.len()];
        while heap.len() > 1 {
            let (Some(Reverse(a)), Some(Reverse(b))) = (heap.pop(), heap.pop()) else {
                unreachable!("there are two or more");
            };
            (parent[a.1], parent[b.1]) = (parent.len(), parent.len());
            heap.push(Reverse((a.0 + b.0, parent.len())));
            parent.push(0);
        }
        // the root was created last, so every parent is ready before its children
        let mut depth = vec![0; parent.len()];
        for i in (0..parent.len()).rev().filter(|&i| parent[i] > 0) {
            depth[i] = depth[parent[i]] + 1;
        }
        depth.truncate(counts.len());
        if depth.iter().all(|&d| d <= limit) {
            return depth;
        }
        // flatter counts make a shallower tree
        for c in counts.iter_mut().filter(|c| **c > 0) {
            *c = *c / 2 + 1;
        }
    }
}

/// Holds the bits and the size of the code of each symbol.
type Codes = Vec<(u32, u32)>;

fn codes(lengths: &[u32]) -> Codes {
    let mut next = 0u32;
    let mut out = vec![(0, 0); lengths.len()];
    for size in 1..=15 {
        next <<= 1;
        for i in (0..lengths.len()).filter(|&i| lengths[i] == size) {
            out[i] = (next.reverse_bits() >> (32 - size), size);
            next += 1;
        }
    }
    out
}

/// Writes how the symbols are coded, and returns their codes.
fn write_codes(bits: &mut Bits, counts: &mut [u32]) -> Codes {
    let used: Vec<_> = (0..counts.len()).filter(|&i| counts[i] > 0).collect();
    if used.len() < 2 {
        let only = used.first().copied().unwrap_or(0);
        if only < 256 {
            // short form: one symbol of 8 bits, which then takes no space
            bits.put(0b101, 3);
            bits.put(only as u32, 8);
            return vec![(0, 0); counts.len()];
        }
        // the short form has no room for this symbol, and the long one needs a pair
        counts[0] = 1;
    }
    let sizes = lengths(counts, 15);
    // sizes, with runs of zeros as 17 and 18: symbol, extra value, and extra size
    let mut list = Vec::new();
    let mut i = 0;
    while i < sizes.len() {
        let zeros = sizes[i..].iter().take(138).take_while(|&&s| s == 0).count();
        let (item, n) = match zeros {
            0..=2 => ((sizes[i] as usize, 0, 0), 1),
            3..=10 => ((17, zeros as u32 - 3, 3), zeros),
            _ => ((18, zeros as u32 - 11, 7), zeros),
        };
        list.push(item);
        i += n;
    }
    let mut kinds = [0; 19];
    list.iter().for_each(|l| kinds[l.0] += 1);
    // there are always two kinds: a tree with a single size would need all symbols in use
    if kinds.iter().filter(|k| **k > 0).count() < 2 {
        kinds[if kinds[0] > 0 { 1 } else { 0 }] = 1;
    }
    let small = lengths(&kinds, 7);
    const ORDER: [usize; 19] = [
        17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    ];
    bits.put(0, 1);
    bits.put(19 - 4, 4);
    ORDER.iter().for_each(|&k| bits.put(small[k], 3));
    bits.put(0, 1);
    let small = codes(&small);
    for (kind, value, size) in list {
        bits.put(small[kind].0, small[kind].1);
        bits.put(value, size);
    }
    codes(&sizes)
}

/// Compresses pixels of a `w` by `h` image into a VP8L chunk.
fn compress(px: &[[u8; 4]], w: usize, h: usize) -> Vec<u8> {
    let solid = px.iter().all(|p| p[3] == 255);
    // as the format orders them: alpha, red, green, and blue
    let px: Vec<u32> = px
        .iter()
        .map(|&[r, g, b, a]| u32::from_be_bytes([a, r, g, b]))
        .collect();
    let steps = steps(&px, w);
    let mut counts = SYMBOLS.map(|n| vec![0u32; n]);
    for step in &steps {
        match *step {
            Step::Color(p) => {
                let [a, r, g, b] = p.to_be_bytes();
                [g, r, b, a]
                    .iter()
                    .zip(&mut counts)
                    .for_each(|(&v, c)| c[v as usize] += 1);
            }
            Step::Recent(slot) => counts[0][280 + slot] += 1,
            Step::Copy { length, distance } => {
                counts[0][256 + split(length).0] += 1;
                counts[4][split(place(distance, w)).0] += 1;
            }
        }
    }
    let mut bits = Bits::default();
    bits.put(0x2F, 8);
    bits.put(w as u32 - 1, 14);
    bits.put(h as u32 - 1, 14);
    // version 0, and then no transform
    bits.put(!solid as u32, 1);
    bits.put(0, 3 + 1);
    // recent colors, and one group of codes for the whole image
    bits.put(1, 1);
    bits.put(CACHE_BITS, 4);
    bits.put(0, 1);
    let codes: Vec<Codes> = counts
        .iter_mut()
        .map(|c| write_codes(&mut bits, c))
        .collect();
    let mut put = |code: usize, symbol: usize, value: u32, size: u32| {
        bits.put(codes[code][symbol].0, codes[code][symbol].1);
        bits.put(value, size);
    };
    for step in &steps {
        match *step {
            Step::Color(p) => {
                let [a, r, g, b] = p.to_be_bytes();
                [g, r, b, a]
                    .iter()
                    .enumerate()
                    .for_each(|(k, &v)| put(k, v as usize, 0, 0));
            }
            Step::Recent(slot) => put(0, 280 + slot, 0, 0),
            Step::Copy { length, distance } => {
                let (symbol, value, size) = split(length);
                put(0, 256 + symbol, value, size);
                let (symbol, value, size) = split(place(distance, w));
                put(4, symbol, value, size);
            }
        }
    }
    chunk(b"VP8L", &bits.finish())
}

fn chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let pad = &[0u8][..data.len() % 2];
    [&name[..], &(data.len() as u32).to_le_bytes(), data, pad].concat()
}

/// Puts frames together in a file. From the second one on, only the area that changed is stored.
#[derive(Default)]
pub struct Webp {
    frames: Vec<u8>,
    count: usize,
    still: Vec<u8>,
    before: Option<RgbaImage>,
}

fn u24(v: usize) -> [u8; 3] {
    let [a, b, c, _] = (v as u32).to_le_bytes();
    [a, b, c]
}

impl Webp {
    /// Adds a frame that stays on screen for `ms` milliseconds.
    pub fn add(&mut self, image: RgbaImage, ms: u32) {
        let (w, h) = (image.width() as usize, image.height() as usize);
        let [x, y, fw, fh] = match &self.before {
            Some(before) => changed(before, &image),
            None => [0, 0, w, h],
        };
        let all = image.as_raw().as_chunks::<4>().0;
        let area: Vec<_> = (y..y + fh)
            .flat_map(|y| &all[y * w + x..][..fw])
            .copied()
            .collect();
        let pixels = compress(&area, fw, fh);
        // no blending: the new pixels replace the old ones, also where they are transparent
        let head = [
            u24(x / 2),
            u24(y / 2),
            u24(fw - 1),
            u24(fh - 1),
            u24(ms as usize),
        ]
        .concat();
        self.frames
            .extend(chunk(b"ANMF", &[&head[..], &[2], &pixels].concat()));
        self.still = if self.count == 0 { pixels } else { Vec::new() };
        self.count += 1;
        self.before = Some(image);
    }

    /// Returns the file. More than one frame makes an animation that repeats forever.
    pub fn finish(self) -> Vec<u8> {
        let mut body = b"WEBP".to_vec();
        match (self.count, self.before) {
            (2.., Some(image)) => {
                let (w, h) = (image.width() as usize - 1, image.height() as usize - 1);
                // flags: animation and transparency
                body.extend(chunk(
                    b"VP8X",
                    &[&[0x12, 0, 0, 0][..], &u24(w), &u24(h)].concat(),
                ));
                // no background color, and no end to the repetitions
                body.extend(chunk(b"ANIM", &[0; 6]));
                body.extend(self.frames);
            }
            _ => body.extend(self.still),
        }
        chunk(b"RIFF", &body)
    }
}

/// Returns the area that differs: x, y, width, and height. The format only accepts even places.
fn changed(a: &RgbaImage, b: &RgbaImage) -> [usize; 4] {
    let (mut left, mut top, mut right, mut bottom) = (usize::MAX, usize::MAX, 0, 0);
    for ((x, y, p), q) in a.enumerate_pixels().zip(b.pixels()) {
        if p != q {
            let (x, y) = (x as usize, y as usize);
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
        }
    }
    if right == 0 {
        // an equal frame still needs its time on screen
        return [0, 0, 1, 1];
    }
    let (left, top) = (left & !1, top & !1);
    [left, top, right - left, bottom - top]
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn read(file: &[u8]) -> RgbaImage {
        image::load_from_memory_with_format(file, image::ImageFormat::WebP)
            .unwrap()
            .to_rgba8()
    }

    #[test]
    fn what_is_written_is_read_back() {
        let mut seed = 1u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed
        };
        let noisy = RgbaImage::from_fn(97, 61, |_, _| Rgba(noise().to_be_bytes()));
        // very uneven counts, which ask for codes longer than the limit
        let uneven = RgbaImage::from_fn(300, 200, |x, y| {
            let v = (noise() >> 1).leading_zeros() as u8 * 9;
            Rgba([v, v ^ (x / 50) as u8, (y % 7) as u8, 255])
        });
        let dots = RgbaImage::from_fn(200, 120, |x, y| {
            Rgba([255, 90, 0, ((x % 10) * (y % 5) * 7) as u8])
        });
        let plain = |w, h, p| RgbaImage::from_pixel(w, h, Rgba(p));
        let list = [
            noisy,
            uneven,
            dots,
            plain(1, 1, [9, 8, 7, 6]),
            plain(1, 90, [0; 4]),
            plain(5000, 3, [1, 2, 3, 255]),
            plain(2, 2, [0, 0, 0, 255]),
        ];
        for image in list {
            let mut out = Webp::default();
            out.add(image.clone(), 0);
            assert_eq!(read(&out.finish()), image, "{:?}", image.dimensions());
        }
    }
}
