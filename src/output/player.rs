//! Plays a GIF in the terminal, in its own time, until Ctrl+C or the end that was asked for.

use super::ansi::{check, write_cells};
use crate::{Code, Colors, Converter, Error, Feature, Grid, Limits, Options, Result, open_bytes};
use crossterm::{
    cursor::{Hide, Show},
    event::{Event, KeyCode, KeyModifiers, poll, read},
    execute, terminal,
};
use std::{
    io::{Write, stdout},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

fn failed(e: std::io::Error) -> Error {
    Error::new(Code::OutputFailed, format!("the terminal failed: {e}"))
}

/// Gives the terminal back as it was, even when something fails.
struct Screen;

impl Screen {
    fn enter() -> Result<Self> {
        terminal::enable_raw_mode().map_err(failed)?;
        let screen = Self;
        execute!(stdout(), Hide).map_err(failed)?;
        Ok(screen)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // nothing else can be done if the terminal is already gone
        let _ = write!(stdout(), "\x1b[0m\r\n");
        let _ = execute!(stdout(), Show);
        let _ = terminal::disable_raw_mode();
    }
}

#[derive(PartialEq)]
enum Next {
    Continue,
    Resized,
    Quit,
}

/// When an animation ends by itself. The default is never.
#[derive(Clone, Copy, Default)]
pub struct Playing {
    /// Times that it plays from start to end; 0 is without a limit.
    pub loops: u32,
    /// Time on the screen in milliseconds; 0 is without a limit.
    pub ms: u64,
}

/// What is left to play. It outlives a [`Player`], which starts again when the window changes size.
struct Left {
    loops: Option<u32>,
    until: Option<Instant>,
}

impl Left {
    fn new(playing: Playing) -> Self {
        let time = (playing.ms > 0).then(|| Duration::from_millis(playing.ms));
        Self {
            loops: (playing.loops > 0).then_some(playing.loops),
            until: time.and_then(|t| Instant::now().checked_add(t)),
        }
    }

    /// Counts a complete turn and tells whether it was the last one.
    fn turn_ends(&mut self) -> bool {
        self.loops = self.loops.map(|n| n - 1);
        self.loops == Some(0)
    }
}

struct Player<'a> {
    left: &'a mut Left,
    colors: Colors,
    shown: Option<Grid>,
    drawn_at: Instant,
    /// When the next frame should appear.
    due: Instant,
    stop: Arc<AtomicBool>,
}

impl<'a> Player<'a> {
    fn new(colors: Colors, stop: &Arc<AtomicBool>, left: &'a mut Left) -> Self {
        let now = Instant::now();
        Self {
            left,
            colors,
            shown: None,
            drawn_at: now,
            due: now,
            stop: stop.clone(),
        }
    }

    fn repeat(&mut self, grids: &[Grid]) -> Result<Next> {
        loop {
            for grid in grids {
                let next = self.step(grid)?;
                if next != Next::Continue {
                    return Ok(next);
                }
            }
            if self.left.turn_ends() {
                return Ok(Next::Quit);
            }
        }
    }

    /// Shows a frame and waits for its time. A late frame is skipped, but the picture never stays still for long.
    fn step(&mut self, grid: &Grid) -> Result<Next> {
        let end = self.due + Duration::from_millis(grid.ms as u64);
        let late = Instant::now() > end;
        if !late || self.shown.is_none() || self.drawn_at.elapsed() > Duration::from_millis(250) {
            self.draw(grid)?;
        }
        self.due = end;
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Ok(Next::Quit);
            }
            let now = Instant::now();
            if self.left.until.is_some_and(|until| now >= until) {
                return Ok(Next::Quit);
            }
            let next = self.left.until.map_or(end, |until| until.min(end));
            let left = next.saturating_duration_since(now);
            // short waits, so that a request to stop is seen
            if poll(left.min(Duration::from_millis(100))).map_err(failed)? {
                match read().map_err(failed)? {
                    Event::Resize(..) => return Ok(Next::Resized),
                    Event::Key(k) => {
                        let ctrl_c = k.code == KeyCode::Char('c')
                            && k.modifiers.contains(KeyModifiers::CONTROL);
                        if ctrl_c || matches!(k.code, KeyCode::Char('q') | KeyCode::Esc) {
                            return Ok(Next::Quit);
                        }
                    }
                    _ => {}
                }
            } else if Instant::now() >= end {
                return Ok(Next::Continue);
            }
        }
    }

    fn draw(&mut self, grid: &Grid) -> Result<()> {
        let mut out = stdout().lock();
        out.write_all(update(self.shown.as_ref(), grid, self.colors).as_bytes())
            .and_then(|()| out.flush())
            .map_err(failed)?;
        self.shown = Some(grid.clone());
        self.drawn_at = Instant::now();
        Ok(())
    }
}

/// TP06: codes that turn the frame on the screen into the new one. The cursor starts and ends on the last line.
fn update(old: Option<&Grid>, new: &Grid, colors: Colors) -> String {
    let mut out = String::new();
    if old.is_some() && new.rows > 1 {
        out += &format!("\x1b[{}A", new.rows - 1);
    }
    for (y, row) in new.cells.chunks(new.cols).enumerate() {
        if y > 0 {
            out.push_str("\r\n");
        }
        let Some(old) = old else {
            write_cells(&mut out, row, colors);
            continue;
        };
        let before = &old.cells[y * new.cols..][..new.cols];
        let mut x = 0;
        while x < new.cols {
            let same = (x..new.cols).take_while(|&i| row[i] == before[i]).count();
            x += same;
            let changed = (x..new.cols).take_while(|&i| row[i] != before[i]).count();
            if changed > 0 {
                out += &format!("\x1b[{}G", x + 1);
                write_cells(&mut out, &row[x..x + changed], colors);
            }
            x += changed;
        }
    }
    out
}

/// Plays an animation in the terminal until its end, Ctrl+C, `q`, Esc, or SIGTERM, and gives the terminal back as it was.
///
/// `bytes` is the whole file, because a new window size starts it again.
pub fn play(
    bytes: &[u8],
    limits: &Limits,
    options: &Options,
    colors: Colors,
    playing: Playing,
) -> Result<()> {
    // errors show up before the screen changes
    let mut test = Converter::new(options.clone())?;
    test.method().require(Feature::Terminal)?;
    let mut frames = open_bytes(bytes.to_vec(), limits, options)?;
    if let Some(frame) = frames.next() {
        check(&test.convert(&frame?)?, colors)?;
    }
    let mut left = Left::new(playing);
    on_screen(|stop| run(bytes, limits, options, colors, stop, &mut left))
}

/// Plays frames that are already drawn, until their end or Ctrl+C. What does not fit in the window is not shown.
pub fn replay(grids: &[Grid], colors: Colors, playing: Playing) -> Result<()> {
    for grid in grids {
        grid.method.require(Feature::Terminal)?;
        check(grid, colors)?;
    }
    let mut left = Left::new(playing);
    on_screen(|stop| {
        let (width, height) = window();
        let part = |g: &Grid| top_left(g, width, height);
        let grids: Vec<_> = grids.iter().map(part).collect();
        Player::new(colors, stop, &mut left).repeat(&grids)
    })
}

/// Returns the columns and rows of the window. A terminal that does not know them, as in some containers, counts as 80
/// by 24.
pub fn window() -> (usize, usize) {
    let (cols, rows) = terminal::size().unwrap_or_default();
    let known = |n: u16, usual| if n == 0 { usual } else { n as usize };
    (known(cols, 80), known(rows, 24))
}

fn top_left(grid: &Grid, width: usize, height: usize) -> Grid {
    let (cols, rows) = (grid.cols.min(width.max(1)), grid.rows.min(height.max(1)));
    let row = |y: usize| &grid.cells[y * grid.cols..][..cols];
    Grid {
        cols,
        rows,
        cells: (0..rows).flat_map(row).copied().collect(),
        ..grid.clone()
    }
}

/// Runs `show` until the person leaves, and again when the window changes size. The terminal is given back at the end.
fn on_screen(mut show: impl FnMut(&Arc<AtomicBool>) -> Result<Next>) -> Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    #[cfg(unix)]
    for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGHUP] {
        signal_hook::flag::register(signal, stop.clone()).map_err(failed)?;
    }
    let _screen = Screen::enter()?;
    while show(&stop)? == Next::Resized {
        // what was on the screen has moved, so it starts clean
        write!(stdout(), "\x1b[0m\x1b[2J\x1b[H").map_err(failed)?;
    }
    Ok(())
}

fn run(
    bytes: &[u8],
    limits: &Limits,
    options: &Options,
    colors: Colors,
    stop: &Arc<AtomicBool>,
    left: &mut Left,
) -> Result<Next> {
    let (width, height) = window();
    let mut conv = Converter::new(options.clone())?;
    let mut player = Player::new(colors, stop, left);
    let mut grids = Vec::new();
    for frame in open_bytes(bytes.to_vec(), limits, options)? {
        let frame = frame?;
        if grids.is_empty() {
            conv.fit(width, height);
            player.due = Instant::now();
        }
        let grid = conv.convert(&frame)?;
        let next = player.step(&grid)?;
        if next != Next::Continue {
            return Ok(next);
        }
        grids.push(grid);
    }
    if player.left.turn_ends() {
        return Ok(Next::Quit);
    }
    // from the second time on, everything is ready
    player.due = player.due.max(Instant::now());
    player.repeat(&grids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cell, find};

    fn grid(text: &str) -> Grid {
        let cell = |char| Cell {
            char,
            fg: None,
            bg: None,
        };
        Grid {
            lines: Vec::new(),
            cols: 3,
            rows: 2,
            cells: text.chars().map(cell).collect(),
            method: find("ramp").unwrap(),
            light: false,
            cell_height: 2.0,
            ms: 50,
        }
    }

    #[test]
    fn only_changed_cells_are_written() {
        let (a, b) = (grid("abcdef"), grid("aXcdeY"));
        assert_eq!(update(None, &a, Colors::None), "abc\r\ndef");
        assert_eq!(
            update(Some(&a), &b, Colors::None),
            "\x1b[1A\x1b[2GX\r\n\x1b[3GY"
        );
        assert_eq!(update(Some(&a), &a, Colors::None), "\x1b[1A\r\n");
    }
}
