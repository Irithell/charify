//! Text with terminal color codes.

use crate::{
    Cell, Feature, Grid, Result,
    color::{Rgb, to_16, to_256},
};
use clap::ValueEnum;
use serde::Deserialize;
use std::fmt::Write;

/// Selects how many colors to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Deserialize)]
pub enum Colors {
    /// Any color.
    #[value(name = "24bit")]
    #[serde(rename = "24bit")]
    Rgb,
    /// The 240 fixed colors of the 256-color table.
    #[value(name = "256")]
    #[serde(rename = "256")]
    C256,
    /// The basic colors. Each theme changes them, so the result may be far from the image.
    #[value(name = "16")]
    #[serde(rename = "16")]
    C16,
    /// Characters only.
    #[value(name = "none")]
    #[serde(rename = "none")]
    None,
}

/// Returns characters with color codes; every line ends with the normal color. Fails for mosaic methods without color.
pub fn ansi(grid: &Grid, colors: Colors) -> Result<String> {
    check(grid, colors)?;
    let mut out = String::new();
    for (y, row) in grid.cells.chunks(grid.cols).enumerate() {
        if y > 0 {
            out.push('\n');
        }
        write_cells(&mut out, row, colors);
    }
    Ok(out)
}

pub fn check(grid: &Grid, colors: Colors) -> Result<()> {
    grid.method.require(Feature::Ansi)?;
    match colors {
        Colors::None => grid.method.require(Feature::ColorNone),
        _ => Ok(()),
    }
}

/// Writes cells that are side by side, changing the color only when needed.
pub fn write_cells(out: &mut String, cells: &[Cell], colors: Colors) {
    let (mut fg, mut bg) = (None, None);
    for c in cells {
        if colors != Colors::None {
            let (new_fg, new_bg) = (
                c.fg.map(|c| code(c, colors, 38)),
                c.bg.map(|c| code(c, colors, 48)),
            );
            if bg.is_some() && new_bg.is_none() || fg.is_some() && new_fg.is_none() && !c.is_blank()
            {
                out.push_str("\x1b[0m");
                (fg, bg) = (None, None);
            }
            if new_fg != fg && new_fg.is_some() && !c.is_blank() {
                out.push_str(new_fg.as_deref().unwrap_or_default());
                fg = new_fg;
            }
            if new_bg != bg {
                out.push_str(new_bg.as_deref().unwrap_or_default());
                bg = new_bg;
            }
        }
        out.push(c.char);
    }
    if fg.is_some() || bg.is_some() {
        out.push_str("\x1b[0m");
    }
}

/// `layer` is 38 for the letter and 48 for the background.
fn code(c: Rgb, colors: Colors, layer: u8) -> String {
    let mut out = String::new();
    // writing to a String never fails
    let _ = match colors {
        Colors::Rgb => write!(out, "\x1b[{layer};2;{};{};{}m", c[0], c[1], c[2]),
        Colors::C256 => write!(out, "\x1b[{layer};5;{}m", to_256(c)),
        Colors::C16 => {
            let n = to_16(c);
            let bright = if n > 7 { 60 - 8 } else { 0 };
            write!(out, "\x1b[{}m", layer - 8 + bright + n)
        }
        Colors::None => Ok(()),
    };
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(char: char, fg: Option<Rgb>, bg: Option<Rgb>) -> Cell {
        Cell { char, fg, bg }
    }

    fn written(cells: &[Cell], colors: Colors) -> String {
        let mut out = String::new();
        write_cells(&mut out, cells, colors);
        out
    }

    #[test]
    fn color_changes_only_when_needed_and_always_ends() {
        let red = Some([255, 0, 0]);
        let row = [
            cell('⣿', red, None),
            cell('⠀', Some([0, 9, 0]), None),
            cell('⣿', red, None),
        ];
        assert_eq!(written(&row, Colors::Rgb), "\x1b[38;2;255;0;0m⣿⠀⣿\x1b[0m");
        assert_eq!(written(&row, Colors::C256), "\x1b[38;5;196m⣿⠀⣿\x1b[0m");
        assert_eq!(written(&row, Colors::C16), "\x1b[91m⣿⠀⣿\x1b[0m");
        assert_eq!(written(&row, Colors::None), "⣿⠀⣿");
    }

    #[test]
    fn a_cell_without_background_does_not_inherit_one() {
        let row = [
            cell('▀', Some([1, 2, 3]), Some([4, 5, 6])),
            cell(' ', None, None),
        ];
        assert_eq!(
            written(&row, Colors::Rgb),
            "\x1b[38;2;1;2;3m\x1b[48;2;4;5;6m▀\x1b[0m "
        );
    }
}
