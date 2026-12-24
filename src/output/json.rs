//! Drawings as data, for programs.

use crate::{Colors, Error, Feature, Format, Grid, Result, ansi, color::Rgb, text, text_to_copy};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

/// Selects what each frame brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// Only characters.
    Text,
    /// Characters with terminal color codes.
    Ansi,
    /// A web page with all the frames.
    Html,
    /// Characters and colors as lists.
    Cells,
    /// A PNG image.
    Png,
    /// A GIF image, animated when it has more than one frame.
    Gif,
    /// A WebP image, animated when it has more than one frame.
    Webp,
}

/// Holds one converted image, as it is written in JSON.
#[derive(Serialize)]
pub struct Data {
    /// Characters in each row.
    pub cols: usize,
    /// Number of rows.
    pub rows: usize,
    /// Name of the method.
    pub algo: &'static str,
    /// Background it was drawn for: `dark` or `light`.
    pub background: &'static str,
    /// Height of a cell divided by its width. Only with cells, to draw them again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell_height: Option<f64>,
    /// Frames, in order.
    pub frames: Vec<FrameData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Page with all the frames, when asked for.
    pub html: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Image with all the frames, when asked for.
    pub image: Option<ImageData>,
}

/// Holds an image as it is written in JSON.
#[derive(Serialize)]
pub struct ImageData {
    /// `png`, `gif`, or `webp`.
    pub format: Format,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Number of frames.
    pub frames: usize,
    /// The file, in standard base64.
    pub base64: String,
}

/// Holds one frame. Only what was asked for is present.
#[derive(Serialize)]
pub struct FrameData {
    /// Milliseconds on screen; 0 for a still image.
    pub ms: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Rows separated by line breaks.
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// The same with color codes.
    pub ansi: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Characters and colors as lists.
    pub cells: Option<Cells>,
}

/// Holds one item per row. A color is 6 hexadecimal digits per cell, or `None` when the drawing has none.
#[derive(Serialize)]
pub struct Cells {
    /// Characters.
    pub chars: Vec<String>,
    /// Colors of the characters.
    pub fg: Option<Vec<String>>,
    /// Colors behind the characters.
    pub bg: Option<Vec<String>>,
    /// Width of each character, in ninths of a column. Only when they differ.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widths: Option<Vec<Vec<usize>>>,
}

/// Returns the frames as data, with the chosen parts. Fails for a part that the method does not support.
///
/// `html` and `image` stay empty. The page needs grids drawn with [`HTML_CELL_HEIGHT`](crate::HTML_CELL_HEIGHT).
pub fn json(grids: &[Grid], parts: &[Part], colors: Colors, copy: bool) -> Result<Data> {
    let first = grids
        .first()
        .ok_or_else(|| Error::new(crate::Code::InvalidInput, "there are no frames to write"))?;
    let frame = |g: &Grid| -> Result<FrameData> {
        let write = if copy { text_to_copy } else { text };
        let has = |p: Part| parts.contains(&p);
        Ok(FrameData {
            ms: g.ms,
            text: has(Part::Text).then(|| write(g)).transpose()?,
            ansi: has(Part::Ansi).then(|| ansi(g, colors)).transpose()?,
            cells: has(Part::Cells)
                .then(|| g.method.require(Feature::Cells).map(|()| cells(g)))
                .transpose()?,
        })
    };
    Ok(Data {
        cols: first.cols,
        rows: first.rows,
        algo: first.method.name,
        background: if first.light { "light" } else { "dark" },
        cell_height: parts.contains(&Part::Cells).then_some(first.cell_height),
        frames: grids.iter().map(frame).collect::<Result<_>>()?,
        html: None,
        image: None,
    })
}

fn cells(g: &Grid) -> Cells {
    // a transparent cell has no color of its own: it shows the background
    let back = if g.light { [255; 3] } else { [0; 3] };
    let hex = |c: Option<Rgb>| {
        let [r, g, b] = c.unwrap_or(back);
        format!("{r:02x}{g:02x}{b:02x}")
    };
    if g.method.is_proportional() {
        let colored = g.lines.iter().flatten().any(|l| l.cell.fg.is_some());
        let rows = g.lines.iter();
        return Cells {
            chars: (rows
                .clone()
                .map(|r| r.iter().map(|l| l.cell.char).collect()))
            .collect(),
            fg: colored.then(|| {
                let row = |r: &Vec<crate::Letter>| r.iter().map(|l| hex(l.cell.fg)).collect();
                rows.clone().map(row).collect()
            }),
            bg: None,
            widths: Some(
                rows.map(|r| r.iter().map(|l| l.end - l.start).collect())
                    .collect(),
            ),
        };
    }
    let colors = |pick: fn(&crate::Cell) -> Option<Rgb>| {
        g.cells.iter().any(|c| pick(c).is_some()).then(|| {
            let row = |r: &[crate::Cell]| r.iter().map(|c| hex(pick(c))).collect();
            g.cells.chunks(g.cols).map(row).collect()
        })
    };
    let chars = |r: &[crate::Cell]| r.iter().map(|c| c.char).collect();
    Cells {
        chars: g.cells.chunks(g.cols).map(chars).collect(),
        fg: colors(|c| c.fg),
        bg: colors(|c| c.bg),
        widths: None,
    }
}
