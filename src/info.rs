//! What the program says about itself: help, version, methods, and the terminal it runs in.

use crate::{
    answer::Reply,
    config::{VARIABLES, variable},
};
use charify::{
    Colors, Feature, INSTALL_NETWORKS, Method, Options, Param, Result, STEPS, find, methods,
    missing_networks, networks_dir, params_of,
};
use clap::{Arg, Command, ValueEnum};
use crossterm::terminal;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    env::consts::{ARCH, OS},
    io::{IsTerminal, stdout},
};

pub const VERSION: &str = match option_env!("CHARIFY_VERSION") {
    Some(version) => version,
    None => "dev",
};

const HELP: &str = r#"
      _                _  __
  ___| |__   __ _ _ __(_)/ _|_   _
 / __| '_ \ / _` | '__| | |_| | | |
| (__| | | | (_| | |  | |  _| |_| |
 \___|_| |_|\__,_|_|  |_|_|  \__, |
                             |___/

charify - Image & GIF to Braille, Block, and ASCII Art
Version: {version}

USAGE:
    charify <COMMAND> [FLAGS] [ARGS...]

COMMANDS:
    convert  [flags] <file | dir | ->...     Convert images and print the result as JSON
    show     [flags] <file | ->              Draw an image, or play a GIF or a saved drawing
    preview  [flags] <method... | --all>     Show methods on a sample image, with and without color
    methods  [name]                          List every drawing method, or the parameters of one
    config   [flags]                         Print every option in use, ready for --config
    worker   [flags]                         Run persistent JSON-lines worker on stdin/stdout
    doctor                                   Report terminal, version, fonts, and neural networks
    font     <install | path | remove>       Add the font of the block symbols to your fonts
             <export> <dir>                  Write that font, and a rule to prefer it, to a folder
    completions <bash|zsh|fish>              Print the shell completion script
    version                                  Print version information as JSON
    help                                     Print this help message

    Run charify <COMMAND> -h to list the flags of a command. Common flags can also go before the command.

COMMON FLAGS:
{flags}
EXAMPLES:
    charify show ./photo.png
    charify show --copy ./photo.png
    charify preview quadrants-otsu
    charify preview BL02 DI09 xdog
    charify preview --all
    charify convert --cols 40 ./photo.png
    charify convert --out ./photo.html ./photo.png
    charify convert --out ./drawing.json ./animation.gif
    charify show ./drawing.json
    charify convert --cols 60 --width 800 --out ./drawing.png ./photo.png
    charify convert --config '{"algo":"xdog","params":{"xdog":{"strength":12}}}' ./photo.png
    cat ./photo.png | charify convert -
    charify worker --concurrency 4
"#;

/// Returns whether a flag needs a value after it. `--light` alone is enough, and `--light=false` turns it off.
pub fn takes_value(arg: &Arg) -> bool {
    arg.get_action().takes_values() && !arg.is_require_equals_set()
}

/// Returns the opening screen. The common flags come from `command`, so they always match it.
pub fn help(command: &Command) -> String {
    let args: Vec<_> = command
        .get_subcommands()
        .flat_map(Command::get_arguments)
        .collect();
    let mut flags = String::new();
    for (id, _) in VARIABLES {
        let arg = args
            .iter()
            .find(|a| a.get_id() == id)
            .expect("every variable belongs to a flag");
        let values = arg.get_value_names().filter(|_| takes_value(arg));
        let values = values.map_or(String::new(), |v| format!(" <{}>", v[0].to_lowercase()));
        let name = format!("--{}{values}", arg.get_long().unwrap_or_default());
        let help = arg.get_help().map(ToString::to_string).unwrap_or_default();
        let help = help
            .replace("[default: ", "(default: ")
            .replace("] [env", ") [env");
        let default = match arg.get_default_values() {
            [value] if takes_value(arg) => {
                format!(" (default: {})", value.to_string_lossy())
            }
            _ => String::new(),
        };
        flags += &format!("    {name:<28} {help}{default}\n");
    }
    HELP.replace("{version}", &format!("{VERSION} ({OS}/{ARCH})"))
        .replace("{flags}", &flags)
}

/// Returns the build data. Only a release sets the version, commit, and time; a local build is `dev`.
pub fn version() -> Value {
    json!({
        "version": VERSION,
        "commit": option_env!("CHARIFY_COMMIT").unwrap_or("unknown"),
        "built_at": option_env!("CHARIFY_BUILT_AT").unwrap_or("unknown"),
        "rust_version": env!("CHARIFY_RUST_VERSION"),
        "os": OS,
        "arch": ARCH,
    })
}

/// One line of `charify methods`.
#[derive(Serialize)]
pub struct Listed {
    name: &'static str,
    id: &'static str,
    about: &'static str,
    braille: bool,
    mosaic: bool,
    needs_font: bool,
    supports: Vec<Feature>,
}

/// Everything about one method or preparation step.
#[derive(Serialize)]
pub struct Detail {
    #[serde(skip_serializing_if = "Option::is_none", flatten)]
    method: Option<Listed>,
    #[serde(skip_serializing_if = "Option::is_none", flatten)]
    step: Option<Step>,
    /// Options that change its drawing, besides the ones that every method uses.
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<Vec<&'static str>>,
    params: Vec<&'static Param>,
}

#[derive(Serialize)]
struct Step {
    name: &'static str,
    about: &'static str,
}

fn listed(m: &Method) -> Listed {
    Listed {
        name: m.name,
        id: m.id,
        about: m.about,
        braille: m.is_braille(),
        mosaic: m.is_mosaic(),
        needs_font: m.needs_font(),
        supports: Feature::ALL
            .into_iter()
            .filter(|f| m.supports(*f))
            .collect(),
    }
}

/// Returns every method with where it works.
pub fn method_list() -> Reply {
    Reply::Methods(methods().iter().map(listed).collect())
}

/// Returns a method, by name or ID, or a preparation step with its parameters.
pub fn method_detail(name: &str) -> Result<Reply> {
    let step = STEPS.iter().find(|s| s.0 == name);
    let (method, step) = match step {
        Some(&(name, about)) => (None, Some(Step { name, about })),
        None => (Some(find(name)?), None),
    };
    let params = params_of(method.map_or(name, |m| m.name));
    Ok(Reply::Method(Box::new(Detail {
        options: method.map(options_of),
        method: method.map(listed),
        step,
        params,
    })))
}

/// Returns the options that change the drawing of a method, among the ones that do not work with all of them.
fn options_of(method: &Method) -> Vec<&'static str> {
    const DEPENDENT: [&str; 13] = [
        "threshold",
        "edge",
        "invert",
        "color",
        "raw_color",
        "contrast",
        "bright",
        "levels",
        "gray",
        "resize",
        "local",
        "local_mode",
        "sharp",
    ];
    let options = Options {
        algo: method.name.into(),
        ..Options::default()
    };
    DEPENDENT
        .into_iter()
        .filter(|name| options.uses(name))
        .collect()
}

/// Returns what is known about the terminal; `null` for what is not.
pub fn doctor() -> Value {
    let is_terminal = stdout().is_terminal();
    let size = terminal::size().ok().filter(|_| is_terminal);
    let colors = detect_colors(variable).to_possible_value();
    json!({
        "version": VERSION,
        "os": OS,
        "arch": ARCH,
        "is_terminal": is_terminal,
        "cols": size.map(|s| s.0),
        "rows": size.map(|s| s.1),
        "colors": colors.map(|c| c.get_name().to_string()),
        "colorterm": variable("COLORTERM"),
        "term": variable("TERM"),
        "no_color": variable("NO_COLOR"),
        "fonts": crate::fonts::report(),
        "networks": {
            "built_in": cfg!(feature = "networks"),
            "dir": networks_dir(),
            "missing": missing_networks(),
            "install": (!missing_networks().is_empty()).then_some(INSTALL_NETWORKS),
        },
    })
}

/// Returns the colors that the environment announces.
pub fn detect_colors(var: impl Fn(&str) -> Option<String>) -> Colors {
    let term = var("TERM").unwrap_or_default();
    if var("NO_COLOR").is_some() || term == "dumb" {
        return Colors::None;
    }
    match var("COLORTERM").as_deref() {
        Some("truecolor" | "24bit") => Colors::Rgb,
        _ if term.contains("256color") => Colors::C256,
        _ => Colors::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_follow_the_environment() {
        let check = |vars: &[(&str, &str)]| {
            detect_colors(|k| vars.iter().find(|v| v.0 == k).map(|v| v.1.to_string()))
        };
        assert_eq!(
            check(&[("COLORTERM", "truecolor"), ("TERM", "xterm")]),
            Colors::Rgb
        );
        assert_eq!(check(&[("TERM", "xterm-256color")]), Colors::C256);
        assert_eq!(check(&[("TERM", "xterm")]), Colors::None);
        assert_eq!(
            check(&[("TERM", "dumb"), ("COLORTERM", "truecolor")]),
            Colors::None
        );
        assert_eq!(
            check(&[("NO_COLOR", "1"), ("COLORTERM", "truecolor")]),
            Colors::None
        );
    }
}
