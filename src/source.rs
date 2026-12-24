//! Reading: file type by content, frames, times, rotation, transparency and limits.

use crate::{Code, Error, Options, Result, Warning};
use clap::Args;
use image::{
    AnimationDecoder, DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, RgbaImage,
    codecs::{gif::GifDecoder, webp::WebPDecoder},
};
use std::{
    io::Cursor,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

/// Holds what a file may cost before it is refused. Zero disables a limit.
#[derive(Clone, Debug, Args)]
#[command(next_help_heading = "Limits")]
pub struct Limits {
    /// Size of the input in bytes; 0 disables
    #[arg(long, value_name = "N", default_value_t = 26_214_400)]
    pub max_bytes: u64,
    /// Pixels in each frame; 0 disables
    #[arg(long, value_name = "N", default_value_t = 40_000_000)]
    pub max_pixels: u64,
    /// Frames read from an animation, the rest is cut with a warning; 0 disables
    #[arg(long, value_name = "N", default_value_t = 1000)]
    pub max_frames: u32,
    /// Moment after which reading stops with `ERR_PROCESS_TIMEOUT`.
    #[arg(skip)]
    pub deadline: Option<Instant>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 26_214_400,
            max_pixels: 40_000_000,
            max_frames: 1000,
            deadline: None,
        }
    }
}

impl Limits {
    /// Returns the byte limit, or the largest number when it is disabled.
    pub fn bytes(&self) -> u64 {
        if self.max_bytes == 0 {
            u64::MAX
        } else {
            self.max_bytes
        }
    }

    /// Returns the pixel limit, or the largest number when it is disabled.
    pub fn pixels(&self) -> u64 {
        if self.max_pixels == 0 {
            u64::MAX
        } else {
            self.max_pixels
        }
    }

    /// Fails with `ERR_PROCESS_TIMEOUT` once the deadline has passed.
    pub fn check_time(&self) -> Result<()> {
        check_time(self.deadline)
    }

    pub(crate) fn file_too_large(&self) -> Error {
        let message = format!("image file is larger than {} bytes", self.max_bytes);
        Error::new(Code::InvalidInput, message)
    }
}

/// Holds one image, already composed and turned upright.
pub struct Frame {
    /// Pixels with transparency.
    pub image: RgbaImage,
    /// Milliseconds on screen; 0 for a still image.
    pub ms: u32,
    /// Area without the plain border: x, y, width, and height. It is the same in every frame of an animation.
    pub margins: [usize; 4],
}

impl Frame {
    /// Creates a still frame from an image in memory and measures its margins as the options ask.
    pub fn new(image: RgbaImage, options: &Options) -> Result<Self> {
        if image.width() == 0 || image.height() == 0 {
            return Err(Error::new(Code::InvalidInput, "the image is empty"));
        }
        let mut margins = Margins::new(options);
        margins.add(&image);
        Ok(Self {
            margins: margins.area(),
            image,
            ms: 0,
        })
    }
}

/// PR17: area that differs from the corners, joined over all frames. Four different corners mean no margin.
struct Margins {
    tolerance: usize,
    dirt: f64,
    gap: f64,
    size: (usize, usize),
    corner: Option<[u8; 4]>,
    /// left, top, right and bottom, both ends included
    found: Option<[usize; 4]>,
}

impl Margins {
    fn new(options: &Options) -> Self {
        let params = &options.params;
        Self {
            tolerance: params.whole("crop", "tolerance"),
            dirt: params.num("crop", "dirt"),
            gap: params.num("crop", "gap"),
            size: (0, 0),
            corner: None,
            found: None,
        }
    }

    fn add(&mut self, image: &RgbaImage) {
        let (w, h) = (image.width() as usize, image.height() as usize);
        let px = image.as_raw();
        let at = |i: usize| [px[i * 4], px[i * 4 + 1], px[i * 4 + 2], px[i * 4 + 3]];
        if self.size == (0, 0) {
            self.size = (w, h);
            let corners = [0, w - 1, (h - 1) * w, h * w - 1].map(at);
            let same = corners.iter().all(|c| !self.is_far(c, &corners[0]));
            self.corner = same.then_some(corners[0]);
        }
        let Some(corner) = self.corner else { return };
        let (mut rows, mut cols) = (vec![0usize; h], vec![0usize; w]);
        for (i, p) in px.as_chunks::<4>().0.iter().enumerate() {
            if self.is_far(p, &corner) {
                rows[i / w] += 1;
                cols[i % w] += 1;
            }
        }
        // a few loose points are dirt on the background, not the picture
        let ends = |count: &[usize], across: usize| {
            let full = |&n: &usize| n as f64 > across as f64 * self.dirt;
            Some((count.iter().position(full)?, count.iter().rposition(full)?))
        };
        if let (Some((l, r)), Some((t, b))) = (ends(&cols, h), ends(&rows, w)) {
            let old = self.found.unwrap_or([l, t, r, b]);
            self.found = Some([old[0].min(l), old[1].min(t), old[2].max(r), old[3].max(b)]);
        }
    }

    fn area(&self) -> [usize; 4] {
        let (w, h) = self.size;
        let Some([l, t, r, b]) = self.found else {
            return [0, 0, w, h];
        };
        let gap = (w.max(h) as f64 * self.gap).round() as usize;
        let (l, t) = (l.saturating_sub(gap), t.saturating_sub(gap));
        [l, t, w.min(r + 1 + gap) - l, h.min(b + 1 + gap) - t]
    }

    fn is_far(&self, a: &[u8; 4], b: &[u8; 4]) -> bool {
        let both_clear = a[3] < 16 && b[3] < 16;
        !both_clear && (0..4).map(|i| a[i].abs_diff(b[i]) as usize).sum::<usize>() > self.tolerance
    }
}

type Images = Box<dyn Iterator<Item = image::ImageResult<image::Frame>>>;

/// Iterates over the frames of a file, decoded one at a time.
pub struct Frames {
    images: Images,
    limits: Limits,
    margins: [usize; 4],
    still: bool,
    total: u32,
    left: u32,
    /// What was suspicious in the file.
    pub warnings: Vec<Warning>,
}

impl Frames {
    /// Returns whether the file has more than one frame.
    pub fn is_animated(&self) -> bool {
        !self.still
    }

    /// Returns how many frames will be read, after the limit.
    pub fn total(&self) -> u32 {
        self.total
    }
}

impl Iterator for Frames {
    type Item = Result<Frame>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        if let Err(e) = self.limits.check_time() {
            return Some(Err(e));
        }
        let frame = match self.images.next()? {
            Ok(frame) => frame,
            Err(e) => return Some(Err(read_error(e))),
        };
        let (n, d) = frame.delay().numer_denom_ms();
        let ms = n / d.max(1);
        Some(Ok(Frame {
            // browsers also show very short frames for 100 ms
            ms: match ms {
                _ if self.still => 0,
                ..20 => 100,
                _ => ms,
            },
            image: frame.into_buffer(),
            margins: self.margins,
        }))
    }
}

fn read_error(e: ImageError) -> Error {
    match e {
        ImageError::Unsupported(_) => Error::new(
            Code::UnsupportedFormat,
            "this file type is not supported; use PNG, JPEG, WebP, BMP, or GIF",
        ),
        ImageError::Limits(_) => Error::new(Code::TooLarge, "the image needs too much memory"),
        e => Error::new(
            Code::DecodeFailed,
            format!("the file is incomplete or damaged ({e})"),
        ),
    }
}

/// Reads a file. Fails if the path is not a file or passes the byte limit.
pub fn read_file(path: &Path, limits: &Limits) -> Result<Vec<u8>> {
    let bad = |e: std::io::Error| {
        let message = format!("could not read {}: {e}", path.display());
        Error::new(Code::InvalidInput, message)
    };
    let info = path.metadata().map_err(bad)?;
    if !info.is_file() {
        let message = format!("{} is not a file", path.display());
        return Err(Error::new(Code::InvalidInput, message));
    }
    if info.len() > limits.bytes() {
        return Err(limits.file_too_large());
    }
    std::fs::read(path).map_err(bad)
}

/// Opens the frames of an image file, recognized by its content.
pub fn open(path: &Path, limits: &Limits, options: &Options) -> Result<Frames> {
    open_bytes(read_file(path, limits)?, limits, options)
}

/// Opens the frames of an image that is already in memory. The options tell how its margins are measured.
pub fn open_bytes(bytes: Vec<u8>, limits: &Limits, options: &Options) -> Result<Frames> {
    if bytes.is_empty() {
        return Err(Error::new(Code::InvalidInput, "image file is empty"));
    }
    if bytes.len() as u64 > limits.bytes() {
        return Err(limits.file_too_large());
    }
    let bytes: Arc<[u8]> = bytes.into();
    let still = |image: RgbaImage| -> Result<Frames> {
        let Frame { image, margins, .. } = Frame::new(image, options)?;
        Ok(Frames {
            images: Box::new(std::iter::once(Ok(image::Frame::new(image)))),
            limits: limits.clone(),
            margins,
            still: true,
            total: 1,
            left: 1,
            warnings: Vec::new(),
        })
    };
    let Some(images) = animation(&bytes, limits)? else {
        return still(decode(&bytes, limits)?);
    };

    // The margins and the number of frames need the whole file, so it is read once before it is drawn
    let (mut margins, mut total, mut only) = (Margins::new(options), 0, None);
    let mut cut = false;
    for image in images {
        limits.check_time()?;
        if limits.max_frames != 0 && total == limits.max_frames {
            cut = true;
            break;
        }
        let image = match image {
            Ok(frame) => frame.into_buffer(),
            // a GIF cut in the middle still shows what came before
            Err(_) if total > 0 => break,
            Err(e) => return Err(read_error(e)),
        };
        margins.add(&image);
        total += 1;
        only = (total == 1).then_some(image);
    }
    if let Some(image) = only {
        return still(image);
    }
    if total == 0 {
        return Err(Error::new(Code::DecodeFailed, "the file has no frames"));
    }
    let warnings = cut.then(|| {
        let message = format!("the animation has more than {total} frames; the rest was cut");
        Warning::new("WARN_FRAMES_CUT", message)
    });
    Ok(Frames {
        images: animation(&bytes, limits)?.expect("the same bytes opened just before"),
        limits: limits.clone(),
        margins: margins.area(),
        still: false,
        total,
        left: total,
        warnings: warnings.into_iter().collect(),
    })
}

/// The frames, when the file may have more than one.
fn animation(bytes: &Arc<[u8]>, limits: &Limits) -> Result<Option<Images>> {
    let data = Cursor::new(bytes.clone());
    Ok(match image::guess_format(bytes).map_err(read_error)? {
        ImageFormat::Gif => {
            let mut d = GifDecoder::new(data).map_err(read_error)?;
            check_size(&mut d, limits)?;
            Some(Box::new(d.into_frames()))
        }
        ImageFormat::WebP => {
            let mut d = WebPDecoder::new(data).map_err(read_error)?;
            check_size(&mut d, limits)?;
            if !d.has_animation() {
                return Ok(None);
            }
            Some(Box::new(d.into_frames()))
        }
        _ => None,
    })
}

fn decode(bytes: &[u8], limits: &Limits) -> Result<RgbaImage> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| read_error(e.into()))?
        .into_decoder()
        .map_err(read_error)?;
    check_size(&mut decoder, limits)?;
    // a broken rotation tag is not a reason to refuse the photo
    let turn = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(read_error)?;
    if let Some(turn) = turn {
        image.apply_orientation(turn);
    }
    Ok(image.into_rgba8())
}

fn check_size(decoder: &mut impl ImageDecoder, limits: &Limits) -> Result<()> {
    let (w, h) = decoder.dimensions();
    if w as u64 * h as u64 > limits.pixels() {
        let message = format!(
            "the image has {w}×{h} pixels; the limit is {}",
            limits.max_pixels
        );
        return Err(Error::new(Code::TooLarge, message));
    }
    let mut memory = image::Limits::no_limits();
    // up to 16 bytes per pixel, with room for what the reader keeps aside
    memory.max_alloc = Some(limits.pixels().saturating_mul(24).max(64 << 20));
    decoder.set_limits(memory).map_err(read_error)
}

/// Fails with `ERR_PROCESS_TIMEOUT` once the deadline has passed.
pub fn check_time(deadline: Option<Instant>) -> Result<()> {
    match deadline {
        Some(end) if Instant::now() > end => {
            let message = "the time limit has passed; use fewer columns, a lighter method, a higher --timeout-ms, or --no-timeout";
            Err(Error::new(Code::ProcessTimeout, message))
        }
        _ => Ok(()),
    }
}

/// Returns the moment that is `ms` milliseconds from now, or `None` when `ms` is 0.
pub fn deadline(ms: u64) -> Option<Instant> {
    (ms > 0)
        .then(|| Instant::now().checked_add(Duration::from_millis(ms)))
        .flatten()
}
