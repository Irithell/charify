//! `charify show`: draws in the terminal, or writes plain text when stdout is not one.

use crate::{
    answer::print,
    config::{Settings, Source, variable},
    convert::{check_frame, font_warning, incompatible, missing_image, read_input},
    info::detect_colors,
};
use charify::*;
use clap::Args;
use std::{
    io::{IsTerminal, Write, stderr, stdout},
    path::PathBuf,
};

#[derive(Args)]
pub struct ShowArgs {
    #[arg(hide = true)]
    file: Option<PathBuf>,
    /// Print text ready to paste: no blanks at the end of the lines, and a code block when the letters need one
    #[arg(long, conflicts_with = "colors", help_heading = "Output")]
    copy: bool,
    /// Number of colors; without it, what the terminal accepts
    #[arg(long, value_enum, help_heading = "Output")]
    colors: Option<Colors>,
    /// Show only this frame, standing still, counting from 1
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..), help_heading = "Output")]
    frame: Option<u32>,
    /// Times that an animation plays before it ends; 0 is until Ctrl+C
    #[arg(
        long = "loop",
        value_name = "N",
        default_value_t = 0,
        help_heading = "Output"
    )]
    loops: u32,
    /// Time that an animation plays before it ends, in milliseconds; 0 is until Ctrl+C
    // another name for the field, or it would take the variable about the time of a conversion
    #[arg(
        long = "timeout-ms",
        value_name = "MS",
        default_value_t = 0,
        help_heading = "Output"
    )]
    play_ms: u64,
    /// Print a color ramp and a sample of each kind of symbol, to check the terminal and its font
    #[arg(long, conflicts_with = "file", help_heading = "Output")]
    test: bool,
    #[command(flatten)]
    pub options: Options,
    #[command(flatten)]
    pub source: Source,
    #[command(flatten)]
    limits: Limits,
}

impl ShowArgs {
    fn playing(&self) -> Playing {
        Playing {
            loops: self.loops,
            ms: self.play_ms,
        }
    }

    /// Returns a warning for each limit of an animation, for when nothing plays.
    fn still(&self) -> Vec<Warning> {
        let given = [
            ("--loop", self.loops > 0),
            ("--timeout-ms", self.play_ms > 0),
        ];
        let say = |name| {
            let message = format!("{name} has no effect: only an animation in a terminal plays");
            Warning::new("WARN_UNUSED_OPTION", message)
        };
        given.iter().filter(|g| g.1).map(|g| say(g.0)).collect()
    }
}

/// Runs the command.
pub fn run(args: ShowArgs, settings: Settings) -> Result<()> {
    if args.test {
        return print(&symbol_test());
    }
    let file = args.file.as_ref().ok_or_else(missing_image)?;
    let (unused, unused_in_drawing) = (settings.unused(true), settings.unused_in_drawing(true));
    let mut options = settings.options;
    let screen = stdout().is_terminal() && !args.copy;
    if screen && options.cols.or(options.rows).is_none() {
        options.cols = Some(window().0.min(120));
    }
    let colors = match args.colors {
        Some(colors) => Some(colors),
        None => screen.then(|| detect_colors(variable)),
    };
    if colors.is_none()
        && settings
            .asked
            .iter()
            .any(|n| n == "color" || n == "raw_color")
    {
        return Err(incompatible(
            "text has no color; drop --color and --raw-color or add --colors",
        ));
    }

    let mut conv = Converter::new(options.clone())?;
    conv.stop_at(args.limits.deadline);
    let bytes = read_input(file, &args.limits)?;
    if is_drawing(&bytes) {
        warn(&unused_in_drawing);
        return show_ready(&args, &bytes, &options, colors, screen);
    }
    warn(&unused);
    if screen {
        conv.method().require(Feature::Terminal)?;
    }
    let frames = open_bytes(bytes.clone(), &args.limits, &options)?;
    warn(&frames.warnings);
    if let (true, Some(colors), None) = (screen && frames.is_animated(), colors, args.frame) {
        warn(&conv.warnings());
        return play(&bytes, &args.limits, &options, colors, args.playing());
    }
    warn(&args.still());
    let wanted = check_frame(args.frame.unwrap_or(1), frames.total())?;
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let last = (conv.convert_all(frames.take(wanted as usize), cores)?).pop();
    warn(&conv.warnings());
    warn(&Vec::from_iter(font_warning(conv.method())));
    let grid = last.ok_or_else(|| Error::new(Code::DecodeFailed, "the file has no frames"))?;
    print_one(&grid, colors, args.copy)
}

/// Shows a drawing that is ready, as it was saved.
fn show_ready(
    args: &ShowArgs,
    bytes: &[u8],
    options: &Options,
    colors: Option<Colors>,
    screen: bool,
) -> Result<()> {
    let (grids, warnings) = read_drawing(bytes, &args.limits, options)?;
    warn(&warnings);
    let method = grids[0].method;
    if screen {
        method.require(Feature::Terminal)?;
    }
    warn(&Vec::from_iter(method.font_warning()));
    warn(&Vec::from_iter(font_warning(method)));
    if let (true, Some(colors), None) = (screen && grids.len() > 1, colors, args.frame) {
        return replay(&grids, colors, args.playing());
    }
    warn(&args.still());
    let n = check_frame(args.frame.unwrap_or(1), grids.len() as u32)?;
    print_one(&grids[n as usize - 1], colors, args.copy)
}

fn print_one(grid: &Grid, colors: Option<Colors>, copy: bool) -> Result<()> {
    print(&match colors {
        _ if copy => text_to_copy(grid)?,
        Some(colors) => ansi(grid, colors)?,
        None => text(grid)?,
    })
}

pub fn warn(list: &[Warning]) {
    for w in list {
        // a closed stderr does not stop the drawing
        let _ = writeln!(stderr(), "{}: {}", w.code, w.message);
    }
}

fn symbol_test() -> String {
    let ramp: String = (0..32)
        .map(|i| format!("\x1b[48;2;{};90;{}m ", i * 8, 255 - i * 8))
        .collect();
    format!(
        "24-bit color, should be a smooth ramp:\n  {ramp}\x1b[0m\n\n\
         Symbols: each line should have 8 drawings between the bars.\n\
         A box or ? means that no font has them: charify font install adds the blocks\n\
         and the braille. Some terminals need to be opened again.\n\
         \x20 |⠁⠃⠇⡇⣇⣧⣷⣿| braille: DI, CO, OT, TP, BL10\n\
         \x20 |▘▝▀▖▌▞▛█| quadrants: BL01, BL02, BL03, CR01, CR03, CR07\n\
         \x20 |░▒▓█░▒▓█| shades: BL04\n\
         \x20 |🬀🬁🬂🬃🬄🬅🬆🬇| sextants: BL05, BL09\n\
         \x20 |🬼🬽🬾🬿🭀🭁🭂🭃| wedges: BL07, BL09\n\
         \x20 |\u{1CD00}\u{1CD01}\u{1CD02}\u{1CD03}\u{1CD04}\u{1CD05}\u{1CD06}\u{1CD07}| octants: BL06\n\
         \x20 |\u{1CE51}\u{1CE52}\u{1CE53}\u{1CE54}\u{1CE55}\u{1CE56}\u{1CE57}\u{1CE58}| separated sextants: BL08\n\
         \x20 |─│┼═ｱｲｳｴ| lines and katakana: GL12\n\n\
         Unlit dots: both sides should look empty.\n\
         \x20 |⠀⠀⠀⠀⠀⠀⠀⠀|        |\n\
         Small circles on the left mean that the font draws the unlit dots, which hides the\n\
         braille drawings: use another font in this terminal, or see charify font export.\n"
    )
}
