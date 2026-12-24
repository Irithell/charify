//! Plain text, for files, logs, and chats.

use crate::{Feature, Grid, Result};

fn lines(grid: &Grid) -> Vec<String> {
    if grid.method.is_proportional() {
        let line = |row: &Vec<crate::Letter>| row.iter().map(|l| l.cell.char).collect();
        return grid.lines.iter().map(line).collect();
    }
    let line = |row: &[crate::Cell]| row.iter().map(|c| c.char).collect();
    grid.cells.chunks(grid.cols).map(line).collect()
}

/// Returns only characters and line breaks. Fails for mosaic methods, whose image is in the colors.
pub fn text(grid: &Grid) -> Result<String> {
    grid.method.require(Feature::Text)?;
    Ok(lines(grid).join("\n"))
}

/// Returns text ready to paste: no blanks at the end of the lines, and a code block when the letters need a fixed width.
pub fn text_to_copy(grid: &Grid) -> Result<String> {
    grid.method.require(Feature::Text)?;
    let blank = [' ', '\u{2800}', '\u{3000}'];
    let lines: Vec<_> = lines(grid)
        .iter()
        .map(|l| l.trim_end_matches(blank).to_string())
        .collect();
    let text = lines.join("\n");
    Ok(
        if grid.method.is_braille() || grid.method.is_proportional() {
            text
        } else {
            format!("```\n{text}\n```")
        },
    )
}
