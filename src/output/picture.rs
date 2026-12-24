//! PNG, GIF, and WebP: the drawing as pixels, in any size.

use crate::{
    Cell, Code, Error, Grid, Limits, Result, blocks,
    color::Rgb,
    filters::{Map, linear},
    font,
    output::webp::Webp,
};
use clap::Args;
use image::{
    Delay, ExtendedColorType, ImageEncoder, RgbaImage,
    codecs::{
        gif::{GifEncoder, Repeat},
        png::{CompressionType, FilterType, PngEncoder},
    },
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fmt, str::FromStr};

/// Selects the kind of image file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// One frame, without loss.
    Png,
    /// Up to 256 colors per frame. A pixel is either opaque or fully transparent.
    Gif,
    /// Any color and transparency.
    Webp,
}

/// Selects a color of the image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paint {
    /// Black or white, by the background that the drawing was made for.
    #[default]
    Auto,
    /// Nothing is painted.
    Transparent,
    /// A fixed color.
    Color(Rgb),
}

impl FromStr for Paint {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, String> {
        let hex = s
            .strip_prefix('#')
            .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
        match (s, hex) {
            ("auto", _) => Ok(Self::Auto),
            ("transparent", _) => Ok(Self::Transparent),
            (_, Some(hex)) => {
                let n = u32::from_str_radix(hex, 16).expect("only hexadecimal digits are left");
                let [_, r, g, b] = n.to_be_bytes();
                Ok(Self::Color([r, g, b]))
            }
            _ => Err("use auto, transparent, or #RRGGBB".into()),
        }
    }
}

impl fmt::Display for Paint {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Auto => f.write_str("auto"),
            Self::Transparent => f.write_str("transparent"),
            Self::Color([r, g, b]) => write!(f, "#{r:02x}{g:02x}{b:02x}"),
        }
    }
}

impl Serialize for Paint {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Paint {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        text.parse()
            .map_err(|why| serde::de::Error::custom(format!("\"{text}\" is not a color; {why}")))
    }
}

impl Paint {
    /// Returns whether a drawing over this color should be made for a light background, or `None` for no color.
    pub fn is_light(self) -> Option<bool> {
        let Self::Color(c) = self else { return None };
        let [r, g, b] = c.map(|v| linear(v as f64 / 255.0));
        // above this light, black has more contrast than white (WCAG)
        Some(0.2126 * r + 0.7152 * g + 0.0722 * b > 0.179)
    }
}

/// Holds how a drawing becomes an image. The comments of the fields are the text of `charify convert -h`.
#[derive(Clone, Debug, Default, PartialEq, Args, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[command(next_help_heading = "PNG, GIF, and WebP")]
pub struct PictureStyle {
    /// Width in pixels, 1 to 16383; with --height, the drawing fits in the middle [default: 10 per column]
    #[arg(long, value_name = "N")]
    pub width: Option<u32>,
    /// Height in pixels, 1 to 16383; without --width, the width follows the drawing
    #[arg(long, value_name = "N")]
    pub height: Option<u32>,
    /// Color behind the drawing: auto, transparent, or #RRGGBB
    #[arg(long, value_name = "COLOR", default_value_t)]
    pub background: Paint,
    /// Color of the drawing with --color none: auto or #RRGGBB
    #[arg(long, value_name = "COLOR", default_value_t, value_parser = ink)]
    pub ink: Paint,
}

fn ink(text: &str) -> std::result::Result<Paint, String> {
    let paint = text.parse().ok().filter(|p| *p != Paint::Transparent);
    paint.ok_or_else(|| "use auto or #RRGGBB".into())
}

/// Largest side of a WebP image; the other formats follow it.
const MOST: u32 = 16_383;

/// Pixels of a column when no size is chosen.
const COLUMN: usize = 10;

impl PictureStyle {
    /// Fails if a value is out of range.
    pub fn check(&self) -> Result<()> {
        for (name, value) in [("width", self.width), ("height", self.height)] {
            if let Some(value) = value.filter(|v| !(1..=MOST).contains(v)) {
                let message = format!("{name} must be from 1 to {MOST}; got {value}");
                return Err(Error::new(Code::InvalidConfig, message));
            }
        }
        if self.ink == Paint::Transparent {
            return Err(Error::new(
                Code::InvalidConfig,
                "ink must be auto or #RRGGBB; got transparent",
            ));
        }
        Ok(())
    }

    /// Returns the size of the image, and the size of the drawing inside it.
    fn sizes(&self, grid: &Grid, stretch: bool) -> ([usize; 2], [f64; 2]) {
        let (cols, rows) = (grid.cols as f64, grid.rows as f64 * grid.cell_height);
        let side = |v: f64| (v.round() as usize).max(1);
        let given = [self.width, self.height].map(|v| v.map(|v| v as usize));
        let size = match given {
            [Some(w), Some(h)] => [w, h],
            [Some(w), None] => [w, side(w as f64 * rows / cols)],
            [None, Some(h)] => [side(h as f64 * cols / rows), h],
            [None, None] => [grid.cols * COLUMN, side(rows * COLUMN as f64)],
        };
        let [w, h] = size.map(|v| v as f64);
        // one side alone already has the shape of the drawing
        if stretch || given.contains(&None) {
            return (size, [w, h]);
        }
        let scale = (w / cols).min(h / rows);
        (size, [cols * scale, rows * scale])
    }
}

/// Holds a finished image file.
pub struct Picture {
    /// Content of the file.
    pub bytes: Vec<u8>,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// Draws the frames as an image. More than one frame makes an animation that repeats forever.
///
/// `stretch` is the one of the [`Options`](crate::Options) that the grids were drawn with.
/// Fails if a character is not in the fonts of the program or if the image passes the limits.
pub fn picture(
    grids: &[Grid],
    format: Format,
    style: &PictureStyle,
    stretch: bool,
    limits: &Limits,
) -> Result<Picture> {
    style.check()?;
    let first = grids
        .first()
        .ok_or_else(|| Error::new(Code::InvalidInput, "there are no frames to write"))?;
    let lacks = |c: &&Cell| !is_drawn(c.char) && !font::has(c.char);
    if let Some(cell) = grids.iter().flat_map(|g| &g.cells).find(lacks) {
        let message = format!(
            "the fonts of the program lack \"{}\"; choose other letters for an image",
            cell.char
        );
        return Err(Error::new(Code::Incompatible, message));
    }
    let ([w, h], inner) = style.sizes(first, stretch);
    if w.max(h) > MOST as usize {
        let message =
            format!("the image would have {w}×{h} pixels; the limit is {MOST} on each side");
        return Err(Error::new(Code::TooLarge, message));
    }
    if (w * h) as u64 > limits.pixels() {
        let message = format!(
            "the image would have {w}×{h} pixels; the limit is {}",
            limits.max_pixels
        );
        return Err(Error::new(Code::TooLarge, message));
    }
    let mut canvas = Canvas::new([w, h], inner, first, style);
    let mut frames = grids.iter().map(|g| {
        limits.check_time()?;
        Ok((canvas.draw(g), g.ms))
    });
    let bytes = match format {
        Format::Png => {
            let (image, _) = frames.next().expect("there is a first frame")?;
            let mut out = Vec::new();
            // flat colors and repeated shapes are smaller without the filters, which are meant for photos
            PngEncoder::new_with_quality(&mut out, CompressionType::Default, FilterType::NoFilter)
                .write_image(&image, w as u32, h as u32, ExtendedColorType::Rgba8)
                .map_err(failed)?;
            out
        }
        Format::Gif => gif(frames)?,
        Format::Webp => {
            let mut out = Webp::default();
            for frame in frames {
                let (image, ms) = frame?;
                out.add(image, ms);
            }
            out.finish()
        }
    };
    Ok(Picture {
        bytes,
        width: w as u32,
        height: h as u32,
    })
}

fn failed(e: impl fmt::Display) -> Error {
    Error::new(
        Code::OutputFailed,
        format!("could not encode the image: {e}"),
    )
}

/// Returns whether the character is made of shapes, and then needs no font.
fn is_drawn(char: char) -> bool {
    matches!(char, ' ' | '\u{2800}'..='\u{28FF}') || blocks::is_block(char)
}

struct Canvas {
    size: [usize; 2],
    /// Left and top of the drawing.
    start: [f64; 2],
    /// Width and height of a cell.
    cell: [f64; 2],
    back: [u8; 4],
    ink: Rgb,
    /// How much of each pixel a character covers, by character and size of the cell.
    masks: HashMap<(char, usize, usize), Map>,
}

impl Canvas {
    fn new(size: [usize; 2], inner: [f64; 2], grid: &Grid, style: &PictureStyle) -> Self {
        let (paper, pen) = if grid.light { (255, 0) } else { (0, 255) };
        Self {
            size,
            start: [0, 1].map(|k| ((size[k] as f64 - inner[k]) / 2.0).floor()),
            cell: [inner[0] / grid.cols as f64, inner[1] / grid.rows as f64],
            back: match style.background {
                Paint::Auto => [paper, paper, paper, 255],
                Paint::Transparent => [0; 4],
                Paint::Color([r, g, b]) => [r, g, b, 255],
            },
            ink: match style.ink {
                Paint::Color(c) => c,
                _ => [pen; 3],
            },
            masks: HashMap::new(),
        }
    }

    fn draw(&mut self, grid: &Grid) -> RgbaImage {
        let [w, h] = self.size;
        let mut px = self.back.repeat(w * h);
        // whole pixels, so that full blocks leave no line between them
        let edge = |k: usize, i: usize| {
            ((self.start[k] + i as f64 * self.cell[k]).round() as usize).min(self.size[k])
        };
        for (i, cell) in grid.cells.iter().enumerate() {
            let (x, y) = (i % grid.cols, i / grid.cols);
            let ([x0, x1], [y0, y1]) = (
                [x, x + 1].map(|i| edge(0, i)),
                [y, y + 1].map(|i| edge(1, i)),
            );
            if let Some(color) = cell.bg {
                for y in y0..y1 {
                    for x in x0..x1 {
                        blend(&mut px, y * w + x, color, 1.0);
                    }
                }
            }
            let color = cell.fg.unwrap_or(self.ink);
            if let '\u{2801}'..='\u{28FF}' = cell.char {
                self.dots(&mut px, cell.char as u32 & 0xFF, x, y, color);
            } else if cell.char != ' ' && cell.char != '\u{2800}' {
                let (cw, ch) = (x1 - x0, y1 - y0);
                let mask = self.masks.entry((cell.char, cw, ch));
                let mask = mask.or_insert_with(|| {
                    blocks::mask(cell.char, cw, ch).unwrap_or_else(|| font::mask(cell.char, cw, ch))
                });
                for (k, &cover) in mask.iter().enumerate() {
                    blend(&mut px, (y0 + k / cw) * w + x0 + k % cw, color, cover);
                }
            }
        }
        for (y, row) in grid.lines.iter().enumerate() {
            use crate::networks::deepaa::COLUMN;
            let [y0, y1] = [y, y + 1].map(|i| edge(1, i));
            for l in row {
                // the last letter may pass the end of the row
                let [x0, x1] = [l.start, l.end].map(|x| {
                    let at = self.start[0] + x as f64 / COLUMN as f64 * self.cell[0];
                    at.round() as usize
                });
                let (cw, ch) = (x1 - x0, y1 - y0);
                if cw * ch == 0 {
                    continue;
                }
                let mask = self.masks.entry((l.cell.char, cw, ch));
                let mask = mask.or_insert_with(|| font::letter(l.cell.char, cw, ch));
                let color = l.cell.fg.unwrap_or(self.ink);
                for (k, &cover) in mask.iter().enumerate().filter(|m| x0 + m.0 % cw < w) {
                    blend(&mut px, (y0 + k / cw) * w + x0 + k % cw, color, cover);
                }
            }
        }
        RgbaImage::from_raw(w as u32, h as u32, px).expect("the buffer has the size of the image")
    }

    /// Draws the round dots of a braille character, at their exact place even when a cell is not a whole number of
    /// pixels wide.
    fn dots(&self, px: &mut [u8], bits: u32, col: usize, row: usize, color: Rgb) {
        // x and y of each bit; the fourth row came later to Unicode, so it breaks the sequence
        const PLACES: [(f64, f64); 8] = [
            (0., 0.),
            (0., 1.),
            (0., 2.),
            (1., 0.),
            (1., 1.),
            (1., 2.),
            (0., 3.),
            (1., 3.),
        ];
        let [w, h] = self.size;
        let [cw, ch] = self.cell;
        // two thirds of the space between dots, so that neighbors do not touch
        let r = (cw / 2.0).min(ch / 4.0) * 0.34;
        for (_, (dx, dy)) in PLACES
            .iter()
            .enumerate()
            .filter(|(i, _)| bits >> i & 1 == 1)
        {
            // steps too small to see: equal dots take much less space in the file
            let snap = |v: f64| (v * 4.0).round() / 4.0;
            let cx = snap(self.start[0] + (col as f64 + 0.25 + dx * 0.5) * cw);
            let cy = snap(self.start[1] + (row as f64 + 0.125 + dy * 0.25) * ch);
            let range = |c: f64, most: usize| {
                (c - r - 1.0).max(0.0) as usize..((c + r + 2.0) as usize).min(most)
            };
            for y in range(cy, h) {
                for x in range(cx, w) {
                    let far = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
                    // a dot smaller than a pixel keeps the light that its area has
                    let cover = (r + 0.5 - far).clamp(0.0, 1.0).min(4.0 * r * r);
                    blend(px, y * w + x, color, ((cover * 16.0).ceil() / 16.0) as f32);
                }
            }
        }
    }
}

/// Puts a color over a pixel, which may be transparent.
fn blend(px: &mut [u8], at: usize, color: Rgb, cover: f32) {
    if cover <= 0.0 {
        return;
    }
    let p = &mut px[at * 4..at * 4 + 4];
    let under = p[3] as f32 / 255.0 * (1.0 - cover);
    let all = cover + under;
    for k in 0..3 {
        p[k] = ((color[k] as f32 * cover + p[k] as f32 * under) / all).round() as u8;
    }
    p[3] = (all * 255.0).round() as u8;
}

type Drawn = Result<(RgbaImage, u32)>;

fn gif(frames: impl Iterator<Item = Drawn>) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        // from 1, the best, to 30: 10 is what the library recommends, and only matters above 256 colors
        let mut encoder = GifEncoder::new_with_speed(&mut out, 10);
        encoder.set_repeat(Repeat::Infinite).map_err(failed)?;
        for frame in frames {
            let (mut image, ms) = frame?;
            for p in image.pixels_mut() {
                p.0 = if p.0[3] < 128 {
                    [0; 4]
                } else {
                    [p.0[0], p.0[1], p.0[2], 255]
                };
            }
            // times are in hundredths of a second
            let delay = Delay::from_numer_denom_ms(ms.saturating_add(5) / 10 * 10, 1);
            encoder
                .encode_frame(image::Frame::from_parts(image, 0, 0, delay))
                .map_err(failed)?;
        }
    }
    Ok(out)
}
