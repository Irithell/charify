//! OT05: DeepAA, which chooses letters as in Japanese text art. MIT, in `assets/networks/DeepAA-LICENSE.txt`.

use super::{
    Cores, Tensor, in_parallel,
    stored::{Stored, stored},
};
use crate::{
    Result,
    methods::contour,
    prep::{Memory, Scene},
};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

pub static NETWORK: Stored = stored!("deepaa", 1);

/// The letters that the network knows, with their widths in a font of 16 pixels.
static LETTERS: LazyLock<Vec<(char, usize)>> = LazyLock::new(|| {
    let line = |line: &str| {
        let (width, letter) = line.split_once(' ')?;
        Some((letter.chars().next()?, width.parse().ok()?))
    };
    let text = include_str!("../../assets/networks/deepaa.txt");
    let read = |l| line(l).expect("each line has a width and a letter");
    text.lines().map(read).collect()
});

/// Width of a column and height of a row, in pixels of that font.
pub const COLUMN: usize = 9;
pub const ROW: usize = 18;

/// Side of the piece of drawing that the network looks at.
const SIDE: usize = 64;
/// Distance from the corner of that piece to the letter.
const PAD: usize = 23;

/// Returns whether the network knows the letter with this width.
pub fn is_letter(char: char, width: usize) -> bool {
    LETTERS.contains(&(char, width))
}

/// What the network said about the pieces already seen, by their points: the best letter, and the best that is not a
/// space. The frames of an animation repeat most of them.
pub type Known = Mutex<HashMap<[u64; SIDE], [usize; 2]>>;

/// Pieces kept, about 40 MB.
const MOST_KNOWN: usize = 1 << 16;

/// A letter and where it starts and ends in its row.
pub type Placed = (char, usize, usize);

/// Locks even if another thread failed while holding it: every entry is complete.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn letters(s: &Scene, memory: &mut Memory) -> Result<Vec<Vec<Placed>>> {
    let (w, h) = (s.cols * COLUMN, s.rows * ROW);
    let ink = contour::dark_lines(
        &s.lum(COLUMN * 2, ROW * 2),
        w * 2,
        h * 2,
        s.edge * s.num("line"),
        s.num("ratio"),
        // 0.8 is the scale of the cut in `dog`
        s.cut * s.num("cut") * 0.8,
    );
    // black lines on white paper, with room around for the pieces at the border
    let (pw, ph) = (w + SIDE, h + SIDE);
    let mut paper = vec![1.0; pw * ph];
    for i in (0..ink.len()).filter(|&i| ink[i]) {
        paper[(i / w + PAD) * pw + i % w + PAD] = 0.0;
    }
    let space = LETTERS.iter().position(|l| l.0 == ' ');
    let deadline = memory.deadline;
    let cores = Cores::take(memory.cores);
    let known = &memory.known;
    in_parallel(s.rows, cores.0, |y| {
        let (mut x, mut row) = (0, Vec::new());
        // a row does not start with a space, nor has two of them together: other programs would join them
        let mut after_space = true;
        while x < w {
            let line = |j: usize| &paper[(y * ROW + j) * pw + x..][..SIDE];
            let bits = |j| line(j).iter().fold(0, |n, &v| n << 1 | (v > 0.0) as u64);
            let points: [u64; SIDE] = std::array::from_fn(bits);
            let seen = lock(known).get(&points).copied();
            let answer = match seen {
                Some(answer) => answer,
                None => {
                    let input = Tensor {
                        channels: 1,
                        w: SIDE,
                        h: SIDE,
                        data: (0..SIDE).flat_map(line).copied().collect(),
                    };
                    let votes = NETWORK.get()?.run(input, 1, deadline)?.data;
                    // the first of the largest
                    let best = |without: Option<usize>| {
                        (0..votes.len())
                            .filter(|&i| Some(i) != without)
                            .reduce(|a, b| if votes[b] > votes[a] { b } else { a })
                            .expect("the network knows many letters")
                    };
                    let answer = [best(None), best(space)];
                    let mut known = lock(known);
                    if known.len() >= MOST_KNOWN {
                        known.clear();
                    }
                    known.insert(points, answer);
                    answer
                }
            };
            let best = answer[after_space as usize];
            let (char, width) = LETTERS[best];
            row.push((char, x, x + width));
            after_space = Some(best) == space;
            x += width;
        }
        Ok(row)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_a_drawing_and_a_width() {
        assert_eq!(LETTERS.len(), 411);
        for &(char, width) in LETTERS.iter() {
            assert!(width > 0);
            let ink: f32 = crate::font::letter(char, width, ROW).iter().sum();
            assert!(ink > 0.5 || char.is_whitespace(), "{char}: {ink}");
        }
    }
}
