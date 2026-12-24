//! Reads back the JSON that the program wrote, so a drawing can be shown or turned into another file.

use crate::{
    Cell, Code, Error, Grid, Letter, Limits, Method, Options, Result, Warning, find,
    networks::deepaa, params::is_narrow,
};
use serde::Deserialize;

/// The whole response. Other fields are ignored.
#[derive(Deserialize)]
struct File {
    data: Option<Drawing>,
}

#[derive(Deserialize)]
struct Drawing {
    cols: usize,
    rows: usize,
    algo: String,
    background: String,
    cell_height: Option<f64>,
    frames: Vec<Frame>,
}

#[derive(Deserialize)]
struct Frame {
    ms: u32,
    cells: Option<Cells>,
}

#[derive(Deserialize)]
struct Cells {
    chars: Vec<String>,
    fg: Option<Vec<String>>,
    bg: Option<Vec<String>>,
    widths: Option<Vec<Vec<usize>>>,
}

fn bad(message: impl Into<String>) -> Error {
    Error::new(Code::InvalidInput, message)
}

/// Returns whether the content is JSON, and not an image: no image file begins with `{`.
pub fn is_drawing(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    bytes.trim_ascii_start().first() == Some(&b'{')
}

/// Reads the frames of a drawing in JSON, made with the `cells` format.
///
/// The file may come from someone else, so everything in it is checked: the limits, and also that no character could
/// give orders to a terminal. Only `max_side` is used from the options.
pub fn read_drawing(
    bytes: &[u8],
    limits: &Limits,
    options: &Options,
) -> Result<(Vec<Grid>, Vec<Warning>)> {
    if bytes.len() as u64 > limits.bytes() {
        return Err(limits.file_too_large());
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let wrong = |e: serde_json::Error| bad(format!("the JSON is not a drawing of charify: {e}"));
    // a file made with --out has only the data
    let mut drawing = match serde_json::from_slice::<File>(bytes).map_err(wrong)?.data {
        Some(drawing) => drawing,
        None => serde_json::from_slice(bytes).map_err(wrong)?,
    };
    let method =
        find(&drawing.algo).map_err(|e| bad(format!("algo of the drawing: {}", e.message)))?;
    let light = match drawing.background.as_str() {
        "light" => true,
        "dark" => false,
        _ => return Err(bad("background of the drawing must be light or dark")),
    };
    let most = options.side_limit();
    let (cols, rows) = (drawing.cols, drawing.rows);
    if cols.max(rows) > most {
        let message = format!(
            "the drawing has {cols} columns and {rows} rows; the limit is {most}. Use --max-side"
        );
        return Err(Error::new(Code::TooLarge, message));
    }
    if cols.min(rows) == 0 || drawing.frames.is_empty() {
        return Err(bad("the drawing is empty"));
    }
    let cell_height = drawing.cell_height.unwrap_or(2.0);
    if !(0.5..=4.0).contains(&cell_height) {
        return Err(bad("cell_height of the drawing must be from 0.5 to 4"));
    }
    let mut warnings = Vec::new();
    let total = limits.max_frames as usize;
    if total != 0 && drawing.frames.len() > total {
        drawing.frames.truncate(total);
        let message = format!("the animation has more than {total} frames; the rest was cut");
        warnings.push(Warning::new("WARN_FRAMES_CUT", message));
    }
    let moves = drawing.frames.len() > 1;
    let mut grids = Vec::with_capacity(drawing.frames.len());
    for (i, frame) in drawing.frames.into_iter().enumerate() {
        limits.check_time()?;
        let place = |e: Error| bad(format!("frame {} of the drawing: {}", i + 1, e.message));
        let cells = frame.cells.ok_or_else(|| {
            bad("the drawing has no cells, only what was written from them; make it with --format cells or --out drawing.json")
        })?;
        let mut grid = Grid {
            cols,
            rows,
            cells: Vec::new(),
            lines: Vec::new(),
            method,
            light,
            cell_height,
            // no time at all would keep a player busy forever
            ms: if moves { frame.ms.max(20) } else { frame.ms },
        };
        if method.is_proportional() {
            grid.lines = letters(cells, &grid).map_err(place)?;
        } else {
            grid.cells = plain(cells, &grid, method).map_err(place)?;
        }
        grids.push(grid);
    }
    Ok((grids, warnings))
}

/// Reads the colors of a row, six hexadecimal digits for each of its `n` characters.
fn colors(rows: &Option<Vec<String>>, y: usize, n: usize) -> Result<Vec<Option<[u8; 3]>>> {
    let Some(rows) = rows else {
        return Ok(vec![None; n]);
    };
    let row = rows.get(y).map_or(&[][..], |r| r.as_bytes());
    if row.len() != n * 6 || !row.iter().all(u8::is_ascii_hexdigit) {
        let message = format!("row {} needs {n} colors of six hexadecimal digits", y + 1);
        return Err(bad(message));
    }
    let digit = |b: u8| (b as char).to_digit(16).expect("checked just above") as u8;
    let color = |c: &[u8]| Some([0, 2, 4].map(|k| digit(c[k]) * 16 + digit(c[k + 1])));
    Ok(row.chunks_exact(6).map(color).collect())
}

fn check_rows(cells: &Cells, grid: &Grid) -> Result<()> {
    if cells.chars.len() != grid.rows {
        let message = format!("it has {} rows, and not {}", cells.chars.len(), grid.rows);
        return Err(bad(message));
    }
    Ok(())
}

fn plain(cells: Cells, grid: &Grid, method: &Method) -> Result<Vec<Cell>> {
    check_rows(&cells, grid)?;
    if method.is_mosaic() && (cells.fg.is_none() || cells.bg.is_none()) {
        return Err(bad(format!("{} needs fg and bg", method.name)));
    }
    // blanks without a color of their own are written with the one of the background
    let back = if grid.light { [255; 3] } else { [0; 3] };
    let mut out = Vec::with_capacity(grid.cols * grid.rows);
    for (y, row) in cells.chars.iter().enumerate() {
        if row.chars().count() != grid.cols {
            let message = format!("row {} does not have {} characters", y + 1, grid.cols);
            return Err(bad(message));
        }
        if let Some(c) = row.chars().find(|&c| !is_narrow(c)) {
            let message = format!(
                "row {} has U+{:04X}, which is not one column wide",
                y + 1,
                c as u32
            );
            return Err(bad(message));
        }
        let fg = colors(&cells.fg, y, grid.cols)?;
        let bg = colors(&cells.bg, y, grid.cols)?;
        for ((char, fg), bg) in row.chars().zip(fg).zip(bg) {
            let mut cell = Cell { char, fg, bg };
            if cell.is_blank() && fg == Some(back) {
                cell.fg = None;
            }
            out.push(cell);
        }
    }
    Ok(out)
}

fn letters(cells: Cells, grid: &Grid) -> Result<Vec<Vec<Letter>>> {
    check_rows(&cells, grid)?;
    let widths = cells.widths.as_deref().unwrap_or_default();
    let mut out = Vec::with_capacity(grid.rows);
    for (y, row) in cells.chars.iter().enumerate() {
        let n = row.chars().count();
        let widths = widths.get(y).map_or(&[][..], |w| w);
        let fg = colors(&cells.fg, y, n)?;
        let (mut start, mut line) = (0, Vec::with_capacity(n));
        for (i, (char, fg)) in row.chars().zip(fg).enumerate() {
            let known = |&&w: &&usize| deepaa::is_letter(char, w);
            let width = *widths
                .get(i)
                .filter(known)
                .ok_or_else(|| bad(format!("row {} needs the width of each letter", y + 1)))?;
            if start >= grid.cols * deepaa::COLUMN {
                return Err(bad(format!("row {} is too long", y + 1)));
            }
            let end = start + width;
            let cell = Cell { char, fg, bg: None };
            line.push(Letter { cell, start, end });
            start = end;
        }
        out.push(line);
    }
    Ok(out)
}
