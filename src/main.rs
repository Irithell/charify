//! Command `charify`: reads flags, runs a subcommand, and reports every result as JSON. The work is in the library.

/// The allocator of musl is slow with several threads: `deepaa` took twice the time.
#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod answer;
mod completions;
mod config;
mod convert;
mod fonts;
mod info;
mod preview;
mod show;
mod worker;

use answer::{Answer, Reply, print};
use charify::{Code, Error, PictureStyle, Result};
use clap::{
    ArgMatches, Args, Command, CommandFactory, FromArgMatches, Parser, Subcommand,
    builder::BoolishValueParser,
    error::{ContextKind, ContextValue, ErrorKind},
    parser::ValueSource,
};
use config::Settings;
use std::{ffi::OsString, process::ExitCode};

const COMMANDS: [&str; 11] = [
    "convert",
    "show",
    "preview",
    "methods",
    "worker",
    "config",
    "doctor",
    "font",
    "completions",
    "version",
    "help",
];

#[derive(Parser)]
#[command(name = "charify", disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    #[command(help_template = "{all-args}")]
    Convert(Box<With<convert::ConvertArgs>>),
    #[command(help_template = "{all-args}")]
    Show(Box<With<show::ShowArgs>>),
    #[command(help_template = "{all-args}")]
    Preview(Box<With<preview::PreviewArgs>>),
    #[command(help_template = "{all-args}")]
    Worker(Box<With<worker::WorkerArgs>>),
    #[command(help_template = "{all-args}")]
    Methods(With<MethodArgs>),
    #[command(help_template = "{all-args}")]
    Config(Box<With<convert::ConfigArgs>>),
    #[command(help_template = "{all-args}")]
    Doctor(Print),
    #[command(help_template = "{all-args}")]
    Font(With<fonts::FontArgs>),
    #[command(help_template = "{all-args}")]
    Version(Print),
}

/// The flags of a command plus the one that all commands accept.
#[derive(Args)]
struct With<T: Args> {
    #[command(flatten)]
    args: T,
    #[command(flatten)]
    print: Print,
}

#[derive(Args)]
struct MethodArgs {
    #[arg(hide = true)]
    name: Option<String>,
}

#[derive(Args)]
#[command(next_help_heading = "Response")]
struct Print {
    /// Indent the JSON; ignored in worker and in batches
    #[arg(long, value_parser = BoolishValueParser::new())]
    pretty: bool,
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // errors found before the flags are read also follow --pretty
    let pretty = args.iter().any(|a| a == "--pretty")
        || config::variable("CHARIFY_PRETTY").is_some_and(|v| {
            matches!(
                v.to_lowercase().as_str(),
                "1" | "true" | "yes" | "y" | "on" | "t"
            )
        });
    match run(args, pretty) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            // stdout may be closed; the exit code still tells the result
            let _ = Answer::new(Err(e)).write(pretty);
            ExitCode::FAILURE
        }
    }
}

/// Runs the command line and returns whether everything worked, when failures were already reported.
fn run(args: Vec<OsString>, pretty: bool) -> Result<bool> {
    let command = Cli::command().mut_subcommands(config::bind);
    let args = hoist(&command, args);
    let name = args.first().map(|a| a.to_string_lossy().into_owned());
    match name.as_deref() {
        None | Some("help" | "--help" | "-h") => {
            return print(&info::help(&command)).map(|()| true);
        }
        Some("completions") => {
            let shell = args
                .get(1)
                .filter(|_| args.len() == 2)
                .map(|a| a.to_string_lossy());
            return print(&completions::script(shell.as_deref(), &COMMANDS)?).map(|()| true);
        }
        _ => {}
    }
    let name = match name.unwrap_or_default().as_str() {
        "--version" | "-v" => "version".to_string(),
        name if COMMANDS.contains(&name) => name.to_string(),
        name => {
            return Err(Error::new(
                Code::InvalidRequest,
                format!("unknown subcommand: {name}"),
            ));
        }
    };
    // clap prints another, longer text for --help
    let short = |a: &OsString| {
        if a == "--help" {
            "-h".into()
        } else {
            a.clone()
        }
    };
    let line = ["charify".into(), name.clone().into()]
        .into_iter()
        .chain(args[1..].iter().map(short));
    let matches = match command.try_get_matches_from(line) {
        Ok(matches) => matches,
        Err(e) if e.kind() == ErrorKind::DisplayHelp => {
            let help = e.to_string().replace(" (see more with '--help')", "");
            return print(&help).map(|()| true);
        }
        Err(e) => return Err(explain(&e, &name, &args)),
    };
    let (_, given) = matches.subcommand().expect("a subcommand was given");
    let task = Cli::from_arg_matches(&matches)
        .map_err(|e| explain(&e, &name, &args))?
        .task;
    let reply = |data| {
        // a reader that closed early already has what it wanted
        let _ = Answer::new(Ok((data, Vec::new()))).write(pretty);
        Ok(true)
    };
    match task {
        Task::Convert(c) => {
            let a = &c.args;
            let settings = Settings::read(given, &a.options, &a.picture, &a.source)?;
            convert::run(c.args, settings, typed(given, "format"), pretty)
        }
        Task::Show(s) => {
            let a = &s.args;
            let settings = Settings::read(given, &a.options, &PictureStyle::default(), &a.source)?;
            show::run(s.args, settings).map(|()| true)
        }
        Task::Preview(p) => {
            let a = &p.args;
            let settings = Settings::read(given, &a.options, &PictureStyle::default(), &a.source)?;
            preview::run(p.args, settings).map(|()| true)
        }
        Task::Worker(w) => {
            let a = &w.args;
            let settings = Settings::read(given, &a.options, &a.picture, &a.source)?;
            worker::run(w.args, settings)
        }
        Task::Config(c) => {
            let a = &c.args;
            let settings = Settings::read(given, &a.options, &a.picture, &a.source)?;
            reply(convert::config(&c.args, settings)?)
        }
        Task::Methods(m) => reply(match &m.args.name {
            Some(name) => info::method_detail(name)?,
            None => info::method_list(),
        }),
        Task::Doctor(_) => reply(Reply::Plain(info::doctor())),
        Task::Font(f) => {
            let _ = Answer::new(Ok(fonts::run(&f.args)?)).write(pretty);
            Ok(true)
        }
        Task::Version(_) => reply(Reply::Plain(info::version())),
    }
}

fn typed(given: &ArgMatches, id: &str) -> bool {
    given.value_source(id) == Some(ValueSource::CommandLine)
}

/// Moves flags given before the command to after it, so `charify --pretty convert` works.
fn hoist(command: &Command, mut args: Vec<OsString>) -> Vec<OsString> {
    let takes_value = |flag: &str| {
        let all = command.get_subcommands().flat_map(Command::get_arguments);
        let mut same = all.filter(|a| a.get_long() == Some(flag));
        same.next().is_some_and(info::takes_value)
    };
    let mut at = 0;
    while let Some(flag) = args
        .get(at)
        .and_then(|a| a.to_str())
        .and_then(|a| a.strip_prefix("--"))
    {
        if matches!(flag, "help" | "version") {
            return args;
        }
        at += if !flag.contains('=') && takes_value(flag) {
            2
        } else {
            1
        };
    }
    if at < args.len() {
        args[..=at].rotate_right(1);
    }
    args
}

/// Rewrites a parser error in one line, with the variable when the value came from the environment.
fn explain(e: &clap::Error, command: &str, args: &[OsString]) -> Error {
    let text = |kind| match e.get(kind) {
        Some(ContextValue::String(s)) => s.clone(),
        Some(ContextValue::Strings(l)) => l.join(", "),
        _ => String::new(),
    };
    let arg = text(ContextKind::InvalidArg);
    let value = text(ContextKind::InvalidValue);
    let flag = arg.split([' ', '=']).next().unwrap_or_default();
    let was_typed = args.iter().any(|a| a.to_string_lossy().starts_with(flag));
    let variable = config::VARIABLES
        .iter()
        .find(|v| format!("--{}", v.0.replace('_', "-")) == flag);
    let source = match variable {
        Some((_, name)) if !was_typed => name,
        _ => flag,
    };
    let (code, message) = match e.kind() {
        ErrorKind::UnknownArgument if arg.starts_with('-') => (
            Code::InvalidRequest,
            format!("unknown {command} flag: {arg}"),
        ),
        ErrorKind::UnknownArgument => (Code::InvalidRequest, format!("unexpected argument: {arg}")),
        ErrorKind::InvalidValue if value.is_empty() => {
            (Code::InvalidConfig, format!("{source} needs a value"))
        }
        ErrorKind::InvalidValue => {
            let valid = text(ContextKind::ValidValue);
            (
                Code::InvalidConfig,
                format!("{source} does not accept \"{value}\"; use one of: {valid}"),
            )
        }
        ErrorKind::ValueValidation => {
            let why = std::error::Error::source(e)
                .map(|s| format!(": {s}"))
                .unwrap_or_default();
            (
                Code::InvalidConfig,
                format!("{source} does not accept \"{value}\"{why}"),
            )
        }
        ErrorKind::ArgumentConflict => {
            let other = text(ContextKind::PriorArg);
            (
                Code::Incompatible,
                format!("{arg} cannot be used with {other}"),
            )
        }
        ErrorKind::MissingRequiredArgument => (Code::InvalidConfig, format!("missing {arg}")),
        _ => (
            Code::InvalidRequest,
            e.to_string().trim().replace('\n', " "),
        ),
    };
    Error::new(code, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn flags_before_the_command_move_after_it() {
        let moved = |line: &str| {
            let args = line.split(' ').map(OsString::from).collect();
            let args = hoist(&Cli::command(), args);
            args.iter()
                .map(|a| a.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(
            moved("--pretty --cols 40 convert a.png"),
            "convert --pretty --cols 40 a.png"
        );
        assert_eq!(moved("--algo=ramp show a.png"), "show --algo=ramp a.png");
        assert_eq!(
            moved("--algo show convert a.png"),
            "convert --algo show a.png"
        );
        assert_eq!(moved("--version"), "--version");
        assert_eq!(moved("--pretty"), "--pretty");
        assert_eq!(moved("convert a.png --pretty"), "convert a.png --pretty");
    }
}
