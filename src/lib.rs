//! Turns images and GIFs into braille, blocks, or ASCII.
//!
//! [`open`] reads the frames, a [`Converter`] draws each one as a [`Grid`], and [`text()`], [`ansi()`], [`html()`], or
//! [`json()`] writes it.
//!
//! ```no_run
//! use charify::{Converter, Limits, Options};
//! let options = Options { cols: Some(30), ..Options::default() };
//! let mut conv = Converter::new(options.clone())?;
//! for frame in charify::open("photo.gif".as_ref(), &Limits::default(), &options)? {
//!     let grid = conv.convert(&frame?)?;
//!     println!("{}", charify::text(&grid)?);
//! }
//! # Ok::<(), charify::Error>(())
//! ```

#![deny(missing_docs)]

pub mod base64;
mod color;
mod error;
mod filters;
mod font;
mod methods;
mod networks;
mod options;
mod output;
mod params;
mod prep;
mod source;

pub use error::{Code, Error, Result, Warning};
pub use font::SYMBOLS as SYMBOL_FONT;
pub use methods::{Feature, Method, find, methods};
pub use networks::{INSTALL_NETWORKS, missing_networks, networks_dir};
pub use options::{ColorFrom, Crop, Gray, LocalMode, Options, Resize, Simplify};
pub use output::{
    ansi::{Colors, ansi},
    html::{HTML_CELL_HEIGHT, html},
    json::{Cells, Data, FrameData, ImageData, Part, json},
    picture::{Format, Paint, Picture, PictureStyle, picture},
    player::{Playing, play, replay, window},
    replay::{is_drawing, read_drawing},
    text::{text, text_to_copy},
};
pub use params::{Kind, Param, Params, STEPS, configurable, hint, params_of};
pub use source::{Frame, Frames, Limits, deadline, open, open_bytes, read_file};

use color::Rgb;
use methods::{Draw, blocks};
use networks::in_parallel;
use prep::{Memory, Scene, Subject};
use source::check_time;
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::Instant,
};

/// Largest number of columns, and of rows, unless [`Options::max_side`] changes it.
pub const MAX_SIDE: usize = 400;

/// Columns when neither these nor the rows are chosen.
pub const DEFAULT_COLS: usize = 30;

/// Holds one character of the drawing and its colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// Character to write.
    pub char: char,
    /// Color of the character.
    pub fg: Option<Rgb>,
    /// Color behind the character.
    pub bg: Option<Rgb>,
}

impl Cell {
    /// Returns whether nothing is painted, and then the letter color does not matter.
    pub(crate) fn is_blank(&self) -> bool {
        matches!(self.char, ' ' | '\u{2800}') && self.bg.is_none()
    }
}

/// Holds a letter of a method whose letters have different widths, in a row 18 units high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter {
    /// Character and its colors.
    pub cell: Cell,
    /// Where it starts. A column has 9 units.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
}

/// Holds one drawn frame. Every output is written from it.
#[derive(Clone, Debug)]
pub struct Grid {
    /// Characters in each row.
    pub cols: usize,
    /// Number of rows.
    pub rows: usize,
    /// Cells, row by row. Empty when the letters have different widths.
    pub cells: Vec<Cell>,
    /// Rows of letters of different widths. Empty in the other methods.
    pub lines: Vec<Vec<Letter>>,
    /// Method that drew it.
    pub method: &'static Method,
    /// Whether it was drawn for a light background.
    pub light: bool,
    /// Height of a cell divided by its width.
    pub cell_height: f64,
    /// Milliseconds on screen; 0 for a still image.
    pub ms: u32,
}

/// Converts the frames of one image, in order. It remembers what a whole animation shares, so use a new one per image.
pub struct Converter {
    options: Options,
    method: &'static Method,
    memory: Memory,
    previous: Option<Previous>,
    /// The last frame of an animation and its subject, when the network looked for one.
    subject: Option<(Frame, Arc<Subject>)>,
}

/// Pixels of the frames that wait to be drawn together, about 160 MB. A larger frame goes alone.
const MOST_WAITING: usize = 40_000_000;

/// Conversions of [`Converter::convert_all`] that are running now.
static CONVERTING: AtomicUsize = AtomicUsize::new(0);

struct Converting;

impl Converting {
    fn start() -> Self {
        CONVERTING.fetch_add(1, SeqCst);
        Self
    }

    fn share(&self, all: usize) -> usize {
        (all / CONVERTING.load(SeqCst).max(1)).max(1)
    }
}

impl Drop for Converting {
    fn drop(&mut self) {
        CONVERTING.fetch_sub(1, SeqCst);
    }
}

/// TP07: what the last drawn frame looked like.
struct Previous {
    look: Vec<f32>,
    grid: Grid,
}

impl Converter {
    /// Creates a converter. Fails if an option is out of range or does not fit the method.
    pub fn new(mut options: Options) -> Result<Self> {
        let method = options.check()?;
        networks::check(&options)?;
        if method.is_proportional() {
            options.cell_height = 2.0; // the shape of its letters
        }
        Ok(Self {
            options,
            method,
            memory: Memory::default(),
            previous: None,
            subject: None,
        })
    }

    /// Returns the drawing method.
    pub fn method(&self) -> &'static Method {
        self.method
    }

    /// Makes the work stop with `ERR_PROCESS_TIMEOUT` at this moment, between frames or inside a neural network.
    pub fn stop_at(&mut self, deadline: Option<Instant>) {
        self.memory.deadline = deadline;
    }

    /// Makes the next frames also fit in a window of `cols` by `rows` characters.
    pub fn fit(&mut self, cols: usize, rows: usize) {
        let o = &mut self.options;
        let wanted = match (o.cols, o.rows) {
            (None, None) => DEFAULT_COLS,
            (wanted, _) => wanted.unwrap_or(cols),
        };
        o.cols = Some(wanted.min(cols).max(1));
        o.rows = Some(o.rows.unwrap_or(rows).min(rows).max(1));
    }

    /// Draws the next frame. Fails if it would pass the limit of columns or rows.
    pub fn convert(&mut self, frame: &Frame) -> Result<Grid> {
        let grid = self.batch(std::slice::from_ref(frame), 1)?.pop();
        Ok(grid.expect("each frame makes one drawing"))
    }

    /// Draws the next frames, up to `at_once` at the same time. The result does not depend on that number.
    ///
    /// Conversions that run at the same time share it, so a batch of animations does not start too much work.
    pub fn convert_all(
        &mut self,
        frames: impl IntoIterator<Item = Result<Frame>>,
        at_once: usize,
    ) -> Result<Vec<Grid>> {
        let converting = Converting::start();
        let mut frames = frames.into_iter();
        let mut out = Vec::new();
        loop {
            let share = converting.share(at_once);
            // the first frame decides the levels of the others
            let most = if self.memory.seen == 0 { 1 } else { share * 2 };
            let (mut batch, mut pixels) = (Vec::new(), 0);
            while batch.len() < most && pixels < MOST_WAITING {
                let Some(frame) = frames.next().transpose()? else {
                    break;
                };
                pixels += frame.image.width() as usize * frame.image.height() as usize;
                batch.push(frame);
            }
            if batch.is_empty() {
                return Ok(out);
            }
            out.extend(self.batch(&batch, share)?);
        }
    }

    /// Draws some frames that follow each other. The very first one must come alone.
    fn batch(&mut self, frames: &[Frame], at_once: usize) -> Result<Vec<Grid>> {
        debug_assert!(self.memory.seen > 0 || frames.len() == 1);
        let deadline = self.memory.deadline;
        let subjects = self.subjects(frames, at_once)?;
        let (options, algo, first) = (&self.options, self.method.name, self.memory.first);
        let ready = in_parallel(frames.len(), at_once, |i| {
            check_time(deadline)?;
            let mut first = first;
            let subject = subjects[i].as_deref();
            let scene = Scene::new(&frames[i], subject, options, algo, &mut first)?;
            let look = (frames[i].ms > 0).then(|| scene.look());
            Ok((scene, look, first))
        })?;
        self.memory.first = ready[0].2;

        // TP07: a frame that looks like the last drawn one repeats it. The inner `None` is one of an earlier batch
        let mut last: Option<usize> = None;
        let mut repeats: Vec<Option<Option<usize>>> = Vec::new();
        for (i, (_, look, _)) in ready.iter().enumerate() {
            let before = match last {
                Some(k) => ready[k].1.as_ref(),
                None => self.previous.as_ref().map(|p| &p.look),
            };
            let same = look.as_ref().zip(before);
            let same = same.is_some_and(|(a, b)| a.len() == b.len() && nearly_equal(a, b));
            repeats.push(same.then_some(last));
            if !same && look.is_some() {
                last = Some(i);
            }
        }

        let to_draw: Vec<_> = (0..frames.len())
            .filter(|&i| repeats[i].is_none())
            .collect();
        let seen = self.memory.seen;
        // the first frame leaves something for the others, and some methods do it in every frame
        let in_order = seen == 0 || self.memory.last.is_some();
        let threads = if in_order {
            1
        } else {
            at_once.min(to_draw.len())
        };
        self.memory.cores = networks::all_cores() / threads.max(1);
        let drawings = if in_order {
            let memory = &mut self.memory;
            let mut one = |&i: &usize| {
                check_time(deadline)?;
                memory.seen = seen + i + 1;
                draw(self.method, options, &ready[i].0, memory)
            };
            to_draw.iter().map(&mut one).collect::<Result<Vec<_>>>()?
        } else {
            in_parallel(to_draw.len(), threads, |k| {
                check_time(deadline)?;
                let mut memory = self.memory.clone();
                memory.seen = seen + to_draw[k] + 1;
                draw(self.method, options, &ready[to_draw[k]].0, &mut memory)
            })?
        };
        self.memory.seen = seen + frames.len();

        let mut drawings = drawings.into_iter();
        let mut grids: Vec<Grid> = Vec::with_capacity(frames.len());
        for (i, frame) in frames.iter().enumerate() {
            let grid = match repeats[i] {
                None => {
                    let (cells, lines) = drawings.next().expect("each of these was drawn");
                    let scene = &ready[i].0;
                    Grid {
                        cols: scene.cols,
                        rows: scene.rows,
                        cells,
                        lines,
                        method: self.method,
                        light: options.light,
                        cell_height: options.cell_height,
                        ms: 0,
                    }
                }
                Some(Some(k)) => grids[k].clone(),
                Some(None) => {
                    let previous = self.previous.as_ref();
                    previous.expect("it was compared above").grid.clone()
                }
            };
            grids.push(Grid {
                ms: frame.ms,
                ..grid
            });
        }
        if let Some(k) = last {
            let look = ready.into_iter().nth(k).and_then(|r| r.1);
            self.previous = Some(Previous {
                look: look.expect("only frames with a look are compared"),
                grid: grids[k].clone(),
            });
        }
        Ok(grids)
    }

    /// Finds the subject of each frame, once for equal frames in a row.
    fn subjects(&mut self, frames: &[Frame], at_once: usize) -> Result<Vec<Option<Arc<Subject>>>> {
        if self.options.crop != Crop::Subject {
            return Ok(vec![None; frames.len()]);
        }
        let key = |f: &Frame| (f.ms > 0, f.image.dimensions());
        let equal = |a: &Frame, b: &Frame| key(a) == key(b) && a.image == b.image;
        let known = self.subject.take();
        let known = known.filter(|k| equal(&k.0, &frames[0]));
        let news: Vec<_> = (0..frames.len())
            .filter(|&i| match i {
                0 => known.is_none(),
                _ => !equal(&frames[i - 1], &frames[i]),
            })
            .collect();
        let threads = networks::u2net::at_once(&self.options.params, frames[0].ms > 0);
        let threads = threads.min(at_once).min(news.len()).max(1);
        let cores = networks::all_cores() / threads;
        let (params, deadline) = (&self.options.params, self.memory.deadline);
        let found = in_parallel(news.len(), threads, |k| {
            networks::u2net::subject(&frames[news[k]], params, cores, deadline).map(Arc::new)
        })?;
        let (mut found, mut last) = (found.into_iter(), known.map(|k| k.1));
        let mut out = Vec::with_capacity(frames.len());
        for i in 0..frames.len() {
            if news.binary_search(&i).is_ok() {
                last = found.next();
            }
            out.push(last.clone());
        }
        let end = frames.last().expect("a batch is never empty");
        if let (Some(last), true) = (last, end.ms > 0) {
            let image = end.image.clone();
            self.subject = Some((Frame { image, ..*end }, last));
        }
        Ok(out)
    }

    /// Returns what was suspicious in the frames converted so far.
    pub fn warnings(&self) -> Vec<Warning> {
        let mut out = Vec::new();
        if self.memory.first.flat {
            out.push(Warning::new(
                "WARN_FLAT_IMAGE",
                "the image has almost no contrast; the drawing may be empty",
            ));
        }
        out.extend(self.method.font_warning());
        out
    }
}

type Drawing = (Vec<Cell>, Vec<Vec<Letter>>);

fn draw(method: &Method, options: &Options, scene: &Scene, memory: &mut Memory) -> Result<Drawing> {
    let braille = |dots: Vec<bool>| (methods::braille(&dots, scene.cols), Some(dots));
    let (chars, dots) = match method.draw {
        Draw::Mosaic(f) => return Ok((f(scene, memory), Vec::new())),
        Draw::Dots(f) => braille(f(scene, memory)),
        Draw::Slow(f) => braille(f(scene, memory)?),
        Draw::Letters(f) => {
            let rows = f(scene, memory)?;
            return Ok((Vec::new(), color_letters(rows, options, scene)));
        }
        Draw::Chars(f) => (f(scene, memory), None),
    };
    let blank = if dots.is_some() { '\u{2800}' } else { ' ' };
    let colors = match (options.color, &dots) {
        (ColorFrom::None, _) => None,
        (ColorFrom::Dots, Some(dots)) => Some(color::of_dots(scene, dots)),
        _ => Some(color::average(scene)),
    };
    let fix = !options.light && !options.raw_color;
    let hidden = scene.hidden();
    let mut shares = HashMap::new();
    let cell = |(i, char): (usize, char)| {
        if hidden.as_ref().is_some_and(|h| h[i]) {
            return Cell {
                char: blank,
                fg: None,
                bg: None,
            };
        }
        let fg = colors.as_ref().map(|c| {
            let share = match fix {
                true => *shares.entry(char).or_insert_with(|| methods::share(char)),
                false => 1.0,
            };
            color::to_rgb(&color::brighten(&c[i], share))
        });
        Cell { char, fg, bg: None }
    };
    Ok((
        chars.into_iter().enumerate().map(cell).collect(),
        Vec::new(),
    ))
}

/// Gives each letter the mean color of the area that it covers.
fn color_letters(
    rows: Vec<Vec<networks::deepaa::Placed>>,
    options: &Options,
    scene: &Scene,
) -> Vec<Vec<Letter>> {
    use networks::deepaa::{COLUMN, ROW};
    let w = scene.cols * COLUMN;
    let colors = match options.color {
        ColorFrom::None => None,
        _ => Some(scene.colors(w, scene.rows)),
    };
    let fix = !options.light && !options.raw_color;
    let mut shares = HashMap::new();
    let mut letter = |y: usize, (char, start, end): (char, usize, usize)| {
        let under = colors
            .as_ref()
            .map(|c| &c[y * w + start..y * w + end.min(w)]);
        let fg = under.and_then(|c| filters::mean_color(c.iter())).map(|c| {
            let share = match fix {
                true => *shares.entry(char).or_insert_with(|| {
                    let ink = font::letter(char, end - start, ROW);
                    ink.iter().sum::<f32>() as f64 / ink.len() as f64
                }),
                false => 1.0,
            };
            color::to_rgb(&color::brighten(&c, share))
        });
        let cell = Cell { char, fg, bg: None };
        Letter { cell, start, end }
    };
    let rows = rows.into_iter().enumerate();
    rows.map(|(y, row)| row.into_iter().map(|l| letter(y, l)).collect())
        .collect()
}

/// Returns whether two frames are close on average and no point clearly moved, so a blinking eye is not lost.
///
/// Both limits, 0.004 of mean and 0.1 of peak, are estimates.
fn nearly_equal(a: &[f32], b: &[f32]) -> bool {
    let (mut sum, mut top) = (0.0, 0.0f32);
    for (p, q) in a.iter().zip(b) {
        let d = (p - q).abs();
        sum += d;
        top = top.max(d);
    }
    sum / (a.len() as f32) < 0.004 && top < 0.1
}
