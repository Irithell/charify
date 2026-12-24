//! `charify preview`: methods on the sample image, with color and without it, to choose by looking.

use crate::{
    answer::write_text,
    config::{Settings, Source, variable},
    convert::incompatible,
    info::detect_colors,
    show::warn,
};
use charify::*;
use clap::Args;
use std::{
    collections::BTreeMap,
    io::{IsTerminal, stdout},
    sync::{
        atomic::{AtomicUsize, Ordering::SeqCst},
        mpsc,
    },
    thread,
};

/// Drawn by the author of this project.
const SAMPLE: &[u8] = include_bytes!("../assets/preview.webp");
const COLS: usize = 40;
const GAP: usize = 2;

#[derive(Args)]
pub struct PreviewArgs {
    #[arg(hide = true)]
    methods: Vec<String>,
    /// Show every method that this terminal can show, in the order of charify methods
    #[arg(long, conflicts_with = "methods", help_heading = "Output")]
    all: bool,
    #[command(flatten)]
    pub options: Options,
    #[command(flatten)]
    pub source: Source,
}

/// Runs the command.
pub fn run(args: PreviewArgs, mut settings: Settings) -> Result<()> {
    if args.methods.is_empty() && !args.all {
        let message = "missing method, by name or ID, as in charify preview atkinson, or --all; see charify methods";
        return Err(Error::new(Code::InvalidRequest, message));
    }
    if let Some(flag) = ["algo", "color"]
        .iter()
        .find(|f| settings.asked.iter().any(|a| a == *f))
    {
        return Err(incompatible(format!(
            "preview does not take --{flag}: the method is its argument, and it draws with color and without it"
        )));
    }
    let screen = stdout().is_terminal();
    let colors = if screen {
        detect_colors(variable)
    } else {
        Colors::None
    };
    let both = colors != Colors::None;
    let mut said = Vec::new();
    let mut list = Vec::new();
    if args.all {
        for method in methods() {
            match hidden(method, colors) {
                Some(why) => said.push((method, Warning::new("WARN_METHOD_SKIPPED", why))),
                None => list.push(method),
            }
        }
    } else {
        // all of them before the first drawing, so that nobody compares an incomplete list
        for name in &args.methods {
            let method = find(name)?;
            if let Some(why) = hidden(method, colors) {
                return Err(Error::new(Code::UnsupportedFeature, why));
            }
            list.push(method);
        }
    }

    settings.options.color = ColorFrom::Average;
    let width = match screen {
        true => window().0,
        false => usize::MAX,
    };
    let options = &mut settings.options;
    if options.cols.or(options.rows).is_none() {
        options.cols = Some(COLS);
    }
    options.cols = options.cols.map(|c| c.min(width));
    let with = |method: &Method| Options {
        algo: method.name.to_string(),
        ..settings.options.clone()
    };
    let mut ready = Vec::new();
    for method in list {
        match Converter::new(with(method)) {
            // this build has no network for the method; if the options asked for one, every method fails
            Err(e) if args.all && e.code == Code::NetworkMissing && method.name == "teed" => {
                let why = format!("{} needs a neural network: {}", method.name, e.message);
                said.push((method, Warning::new("WARN_METHOD_SKIPPED", why)));
            }
            result => {
                result?;
                ready.push(method);
            }
        }
    }
    let names: Vec<_> = ready.iter().map(|m| m.name).collect();
    let unused = settings.unused_by(&names, true);

    let several = args.all || ready.len() > 1;
    let mut row: Vec<Vec<Drawing>> = Vec::new();
    let mut rows = 0;
    let draw_one = |i: usize| draw_method(ready[i], with(ready[i]), colors, width, several);
    let cores = match settings.options.crop {
        // each network takes 170 MB and already keeps the cores busy
        Crop::Subject => 1,
        _ => thread::available_parallelism().map_or(1, usize::from),
    };
    let ended = in_order(ready.len(), cores, draw_one, |i, (drawings, warnings)| {
        let method = ready[i];
        said.extend(warnings.into_iter().map(|w| (method, w)));
        if !several {
            // above the drawing, where a long one does not hide them
            warn(&unused);
            warn(&grouped(&said, false));
            if !screen {
                return write_text(&drawings[0].text);
            }
            let note = match method.supports(Feature::ColorNone) {
                true => "",
                false => "This method has no version without color.\n",
            };
            let (id, name, about) = (method.id, method.name, method.about);
            let drawings = place(&[drawings], both, width);
            return write_text(&format!("{id} {name}: {about}\n{note}{drawings}"));
        }
        // every drawing has the same columns, because the image and the options are the same
        let fit = match screen {
            true => per_row(drawings[0].cols, both, width),
            false => 1,
        };
        row.push(drawings);
        if row.len() < fit && i + 1 < ready.len() {
            return Ok(true);
        }
        let gap = if rows == 0 { "" } else { "\n" };
        rows += 1;
        write_text(&format!(
            "{gap}{}",
            place(&std::mem::take(&mut row), both, width)
        ))
    })?;
    if several && ended {
        warn(&unused);
        warn(&grouped(&said, args.all));
    }
    Ok(())
}

/// Tells why a method cannot be seen in this terminal, if it cannot.
fn hidden(method: &Method, colors: Colors) -> Option<String> {
    let name = method.name;
    if !method.supports(Feature::Terminal) {
        return Some(format!(
            "{name} does not support the terminal, because its letters have different widths; see it with charify convert --algo {name} --out {name}.html <image>"
        ));
    }
    (colors == Colors::None && !method.supports(Feature::ColorNone)).then(|| {
        format!("{name} does not support drawing without color; see it in a terminal with colors")
    })
}

/// Draws one method with color, if there are any, and without it, if it can.
fn draw_method(
    method: &Method,
    mut options: Options,
    colors: Colors,
    width: usize,
    several: bool,
) -> Result<(Vec<Drawing>, Vec<Warning>)> {
    let title = |kind: &str| match several {
        true => format!("{} - {kind}", method.id),
        false => kind.to_string(),
    };
    let (mut drawings, mut warnings) = (Vec::new(), Vec::new());
    if colors != Colors::None {
        let grid = draw(&options, width, &mut warnings)?;
        drawings.push(Drawing::new(title("color"), &grid, ansi(&grid, colors)?));
    }
    if method.supports(Feature::ColorNone) {
        options.color = ColorFrom::None;
        let grid = draw(&options, width, &mut warnings)?;
        drawings.push(Drawing::new(title("no color"), &grid, text(&grid)?));
    }
    if method.needs_animation() {
        let message = format!(
            "{0} is made for animations, and this is one frame; see it with charify show --algo {0} <gif>",
            method.name
        );
        warnings.push(Warning::new("WARN_NEEDS_ANIMATION", message));
    }
    Ok((drawings, warnings))
}

/// Runs `make` for `0..count` in threads and gives each result to `take`, in order, as soon as it is ready. Stops when
/// `take` returns false, and then returns false.
fn in_order<T: Send>(
    count: usize,
    cores: usize,
    make: impl Fn(usize) -> Result<T> + Sync,
    mut take: impl FnMut(usize, T) -> Result<bool>,
) -> Result<bool> {
    let next = AtomicUsize::new(0);
    let (send, receive) = mpsc::channel();
    thread::scope(|s| {
        for _ in 0..cores.min(count) {
            let (next, make, send) = (&next, &make, send.clone());
            s.spawn(move || {
                loop {
                    let i = next.fetch_add(1, SeqCst);
                    // no one receives after an end before time
                    if i >= count || send.send((i, make(i))).is_err() {
                        return;
                    }
                }
            });
        }
        drop(send);
        let mut early = BTreeMap::new();
        let mut turn = 0;
        // owned here, so that leaving the loop closes it
        for (i, made) in receive {
            early.insert(i, made);
            while let Some(made) = early.remove(&turn) {
                if !take(turn, made?)? {
                    return Ok(false);
                }
                turn += 1;
            }
        }
        Ok(true)
    })
}

/// Joins equal warnings. With `by_id`, the ones that only change the method become one, with the IDs.
fn grouped(said: &[(&Method, Warning)], by_id: bool) -> Vec<Warning> {
    let mut groups: Vec<(&str, String, Vec<&str>)> = Vec::new();
    for (method, w) in said {
        let about_it = w.message.strip_prefix(method.name).filter(|_| by_id);
        let (text, id) = match about_it {
            Some(rest) => (rest.replace(method.name, "<name>"), Some(method.id)),
            None => (w.message.clone(), None),
        };
        let at = groups.iter().position(|g| g.0 == w.code && g.1 == text);
        let at = at.unwrap_or_else(|| {
            groups.push((w.code, text, Vec::new()));
            groups.len() - 1
        });
        // with color and without it, the same method warns twice
        let ids = &mut groups[at].2;
        if let Some(id) = id.filter(|id| !ids.contains(id)) {
            ids.push(id);
        }
    }
    let one = |(code, text, ids): (_, String, Vec<_>)| match ids.len() {
        0 | 1 => Warning::new(code, ids.concat() + text.as_str()),
        _ => Warning::new(code, format!("{}: each{text}", ids.join(", "))),
    };
    groups.into_iter().map(one).collect()
}

struct Drawing {
    title: String,
    cols: usize,
    text: String,
}

impl Drawing {
    fn new(title: String, grid: &Grid, text: String) -> Self {
        let cols = grid.cols;
        Self { title, cols, text }
    }
}

/// Draws the sample, no wider than the window. Adds what it warns about to `said`.
fn draw(options: &Options, window: usize, said: &mut Vec<Warning>) -> Result<Grid> {
    let once = |options: &Options| {
        let mut conv = Converter::new(options.clone())?;
        let mut frames = open_bytes(SAMPLE.to_vec(), &Limits::default(), options)?;
        let frame = frames.next().expect("the sample has a frame")?;
        Ok((conv.convert(&frame)?, conv.warnings()))
    };
    let (mut grid, mut warnings) = once(options)?;
    if grid.cols > window {
        // the width came from --rows alone
        let cols = Some(window);
        (grid, warnings) = once(&Options {
            cols,
            ..options.clone()
        })?;
    }
    said.extend(warnings);
    Ok(grid)
}

/// Returns how many methods fit side by side. The drawings of one method are never apart.
fn per_row(cols: usize, both: bool, window: usize) -> usize {
    let pair = if both { cols + GAP + cols } else { cols };
    // the longest title
    match "DI04a - no color".len() < cols + GAP {
        true => ((window + GAP) / (pair + GAP)).max(1),
        false => 1,
    }
}

/// Puts the drawings of some methods side by side, or one below the other when the window has no room for one method.
/// `both` is whether each method has two places, with color and without it.
fn place(methods: &[Vec<Drawing>], both: bool, window: usize) -> String {
    let first = &methods[0][0];
    let slot = first.cols + GAP;
    if both && (slot + first.cols > window || first.title.len() >= slot) {
        let one = |d: &Drawing| format!("{}\n{}\n", d.title, d.text);
        return methods.iter().flatten().map(one).collect();
    }
    // a method that only has color leaves the other place empty, so that the next ones stay in their columns
    let each = if both { 2 } else { 1 };
    let places = methods.iter().flat_map(|m| (0..each).map(|i| m.get(i)));
    let mut lines: Vec<(String, usize)> = Vec::new();
    for (at, drawing) in places.enumerate() {
        let Some(drawing) = drawing else { continue };
        let title = [(drawing.title.as_str(), drawing.title.len())];
        let rows = drawing.text.lines().map(|l| (l, drawing.cols));
        for (y, (text, cols)) in title.into_iter().chain(rows).enumerate() {
            if y == lines.len() {
                lines.push((String::new(), 0));
            }
            let (line, end) = &mut lines[y];
            *line += &" ".repeat(at * slot - *end);
            *line += text;
            *end = at * slot + cols;
        }
    }
    lines.into_iter().map(|(line, _)| line + "\n").collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawings_sit_side_by_side_only_when_they_fit() {
        let drawing = |title: &str, text: &str| Drawing {
            title: title.into(),
            cols: 6,
            text: text.into(),
        };
        let two = || {
            vec![
                drawing("color", "\x1b[91mabcdef\x1b[0m\nghijkl"),
                drawing("no color", "ABCDEF\nGHIJKL"),
            ]
        };
        assert_eq!(
            place(&[two()], true, 14),
            "color   no color\n\x1b[91mabcdef\x1b[0m  ABCDEF\nghijkl  GHIJKL\n"
        );
        assert_eq!(
            place(&[two()], true, 13),
            "color\n\x1b[91mabcdef\x1b[0m\nghijkl\nno color\nABCDEF\nGHIJKL\n"
        );
        let long = vec![drawing("DI09 - color", "abcdef"), drawing("b", "ABCDEF")];
        assert_eq!(
            place(&[long], true, 99),
            "DI09 - color\nabcdef\nb\nABCDEF\n"
        );
        let first = vec![
            drawing("c", "\x1b[91mabcdef\x1b[0m\nghijkl"),
            drawing("n", "ABCDEF\nGHIJKL"),
        ];
        let alone = vec![drawing("only", "uvwxyz")];
        assert_eq!(
            place(
                &[
                    first,
                    alone,
                    vec![drawing("a", "123456"), drawing("b", "7")]
                ],
                true,
                99
            ),
            "c       n       only            a       b\n\
             \x1b[91mabcdef\x1b[0m  ABCDEF  uvwxyz          123456  7\n\
             ghijkl  GHIJKL\n"
        );
    }

    #[test]
    fn methods_that_only_have_color_keep_the_place_of_the_pair() {
        let one = |title: &str| {
            vec![Drawing {
                title: title.into(),
                cols: 6,
                text: "abcdef".into(),
            }]
        };
        let row = [one("a"), one("b")];
        assert_eq!(
            place(&row, true, 99),
            "a               b\nabcdef          abcdef\n"
        );
        assert_eq!(place(&row, false, 99), "a       b\nabcdef  abcdef\n");
    }

    #[test]
    fn as_many_pairs_as_the_window_has_room_for() {
        let fit = |window| per_row(40, true, window);
        assert_eq!(
            [30, 81, 82, 165, 166, 249, 250].map(fit),
            [1, 1, 1, 1, 2, 2, 3]
        );
        assert_eq!((per_row(40, false, 82), per_row(10, true, 200)), (2, 1));
    }

    #[test]
    fn results_come_in_order_and_an_end_before_time_stops_the_rest() {
        let made = AtomicUsize::new(0);
        let make = |i: usize| {
            made.fetch_add(1, SeqCst);
            thread::sleep(std::time::Duration::from_millis(10 - i as u64 % 10));
            Ok(i)
        };
        let mut seen = Vec::new();
        let all = in_order(50, 4, make, |i, n| {
            seen.push((i, n));
            Ok(true)
        });
        assert!(all.unwrap() && seen == (0..50).map(|i| (i, i)).collect::<Vec<_>>());
        made.store(0, SeqCst);
        assert!(!in_order(5000, 4, make, |i, _| Ok(i < 3)).unwrap());
        assert!(made.load(SeqCst) < 100);
    }

    #[test]
    fn warnings_that_only_change_the_method_become_one() {
        let said: Vec<_> = ["octants", "wedges", "ramp"]
            .map(|n| {
                let m = find(n).unwrap();
                (m, Warning::new("W", format!("{n} uses it; try {n}")))
            })
            .into();
        let messages = |list: Vec<Warning>| list.into_iter().map(|w| w.message).collect::<Vec<_>>();
        assert_eq!(
            messages(grouped(&said, true)),
            ["BL06, BL07, GL01: each uses it; try <name>"]
        );
        assert_eq!(
            messages(grouped(&said[..1], true)),
            ["BL06 uses it; try <name>"]
        );
        assert_eq!(messages(grouped(&said, false)).len(), 3);
    }
}
