//! Configuration: JSON, environment variables, and flags, one over the other.

use charify::{Code, Converter, Error, Options, Params, PictureStyle, Result, Warning, hint};
use clap::{ArgMatches, Args, Command, parser::ValueSource};
use serde::Serialize;
use serde_json::{Map, Value};
use std::{env, fs, thread};

/// Every flag that also has an environment variable. A flag wins over its variable.
pub const VARIABLES: [(&str, &str); 14] = [
    ("config", "CHARIFY_CONFIG"),
    ("cols", "CHARIFY_COLS"),
    ("rows", "CHARIFY_ROWS"),
    ("algo", "CHARIFY_ALGO"),
    ("color", "CHARIFY_COLOR"),
    ("light", "CHARIFY_LIGHT"),
    ("concurrency", "CHARIFY_MAX_CONCURRENCY"),
    ("max_bytes", "CHARIFY_MAX_INPUT_BYTES"),
    ("max_pixels", "CHARIFY_MAX_PIXELS"),
    ("max_frames", "CHARIFY_MAX_FRAMES"),
    ("max_side", "CHARIFY_MAX_SIDE"),
    ("timeout_ms", "CHARIFY_PROCESS_TIMEOUT_MS"),
    ("shutdown_timeout_ms", "CHARIFY_SHUTDOWN_TIMEOUT_MS"),
    ("pretty", "CHARIFY_PRETTY"),
];

/// Limits on simultaneous work and on its time.
#[derive(Args)]
#[command(next_help_heading = "Limits")]
pub struct Jobs {
    /// Images, and frames of an animation, converted at the same time [default: CPU count]
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u16).range(1..=256))]
    concurrency: Option<u16>,
    /// Time for each image in milliseconds, checked between frames and inside the neural networks; 0 disables
    #[arg(long, value_name = "MS", default_value_t = 15_000)]
    timeout_ms: u64,
    /// Never stop an image for taking too long, whatever --timeout-ms says
    #[arg(long)]
    no_timeout: bool,
}

impl Jobs {
    /// Returns the time for each image; 0 is without a limit.
    pub fn timeout_ms(&self) -> u64 {
        if self.no_timeout { 0 } else { self.timeout_ms }
    }

    pub fn concurrency(&self) -> usize {
        match self.concurrency {
            Some(n) => n as usize,
            None => thread::available_parallelism().map_or(1, usize::from),
        }
    }
}

/// Where the configuration comes from, besides the flags of each option.
#[derive(Args)]
#[command(next_help_heading = "Configuration")]
pub struct Source {
    /// Options in JSON: a file, or the JSON itself when it begins with {; see charify config
    #[arg(long, value_name = "FILE|JSON")]
    config: Option<String>,
    /// Change a parameter of a method, as in xdog.strength=12; may repeat. See charify methods <name>
    #[arg(long, value_name = "NAME.PARAM=VALUE")]
    set: Vec<String>,
}

/// The options after everything was put together.
#[derive(Clone)]
pub struct Settings {
    pub options: Options,
    pub picture: PictureStyle,
    /// Names of the options asked for one by one, and not in a file that may serve several methods.
    pub asked: Vec<String>,
    /// Methods and steps whose parameters were asked for in the same way.
    pub asked_params: Vec<String>,
}

/// Sizes that only make sense together: a new one drops the pair that came before.
const PAIRS: [[&str; 2]; 2] = [["cols", "rows"], ["width", "height"]];

fn invalid(message: String) -> Error {
    Error::new(Code::InvalidConfig, message)
}

fn fields(value: &impl Serialize) -> Map<String, Value> {
    match serde_json::to_value(value) {
        Ok(Value::Object(map)) => map,
        _ => unreachable!("options are always an object"),
    }
}

/// Returns the names of the options about images.
pub fn picture_names() -> Vec<String> {
    fields(&PictureStyle::default())
        .into_iter()
        .map(|f| f.0)
        .collect()
}

impl Settings {
    /// Puts together the defaults, the JSON, the environment, and the command line, in this order.
    pub fn read(
        given: &ArgMatches,
        options: &Options,
        picture: &PictureStyle,
        source: &Source,
    ) -> Result<Self> {
        let mut all = Self {
            options: Options::default(),
            picture: PictureStyle::default(),
            asked: Vec::new(),
            asked_params: Vec::new(),
        };
        if let Some(config) = &source.config {
            all.put("config", read_json(config)?)?;
        }
        let mut parsed = fields(options);
        parsed.extend(fields(picture));
        parsed.remove("params");
        let known: Vec<_> = given.ids().map(|id| id.as_str()).collect();
        let layer = |from: ValueSource| -> Map<String, Value> {
            let names = parsed.iter().filter(|f| known.contains(&f.0.as_str()));
            names
                .filter(|f| given.value_source(f.0) == Some(from))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        };
        all.put("environment", layer(ValueSource::EnvVariable))?;
        let flags = layer(ValueSource::CommandLine);
        all.asked = flags.keys().cloned().collect();
        all.put("flags", flags)?;
        let mut params = Params::default();
        for text in &source.set {
            params.set_text(text)?;
        }
        all.asked_params = params.groups().map(str::to_string).collect();
        all.options.params.extend(params);
        all.options.max_side = options.max_side;
        Ok(all)
    }

    /// Puts a group of options over the current ones. `place` tells where they came from, for the errors.
    pub fn put(&mut self, place: &str, layer: Map<String, Value>) -> Result<()> {
        let mut options = fields(&self.options);
        let mut picture = fields(&self.picture);
        for pair in PAIRS {
            if pair.iter().any(|name| layer.contains_key(*name)) {
                for name in pair {
                    for map in [&mut options, &mut picture] {
                        map.get_mut(name).map(Value::take);
                    }
                }
            }
        }
        let max_side = self.options.max_side;
        for (name, value) in layer {
            let bad = |e: serde_json::Error| invalid(format!("{place}.{name}: {e}"));
            if name == "params" {
                self.options
                    .params
                    .extend(serde_json::from_value(value).map_err(bad)?);
                options.insert(name, fields(&self.options.params).into());
            } else if options.contains_key(&name) {
                // one at a time, so that an error tells its field
                options.insert(name.clone(), value);
                self.options = serde_json::from_value(options.clone().into()).map_err(bad)?;
            } else if picture.contains_key(&name) {
                picture.insert(name.clone(), value);
                self.picture = serde_json::from_value(picture.clone().into()).map_err(bad)?;
            } else {
                let names = options
                    .keys()
                    .chain(picture.keys())
                    .map(String::as_str)
                    .collect();
                let hint = hint(&name, names);
                return Err(invalid(format!("{place} has no \"{name}\"{hint}")));
            }
        }
        self.options.max_side = max_side;
        Ok(())
    }

    /// Fails if a value is out of range or does not fit the method.
    pub fn check(&self) -> Result<()> {
        self.picture.check()?;
        Converter::new(self.options.clone()).map(|_| ())
    }

    /// Returns a warning for each option that was asked for and changes nothing. `flags` writes them as flags.
    pub fn unused(&self, flags: bool) -> Vec<Warning> {
        self.unused_by(&[&self.options.algo], flags)
    }

    /// The same for several methods: an option that one of them uses gives no warning.
    pub fn unused_by(&self, methods: &[&str], flags: bool) -> Vec<Warning> {
        let who = match methods {
            [one] => one,
            _ => "any of these methods",
        };
        let with = |m: &&str| Options {
            algo: m.to_string(),
            ..self.options.clone()
        };
        let each: Vec<_> = methods.iter().map(with).collect();
        let uses = |n: &str| each.iter().any(|o| o.uses(n));
        let name = |n: &String| match flags {
            true => format!("--{}", n.replace('_', "-")),
            false => n.clone(),
        };
        let picture = picture_names();
        let options = self
            .asked
            .iter()
            .filter(|n| !picture.contains(n) && !uses(n))
            .map(name);
        let params = self
            .asked_params
            .iter()
            .filter(|n| !uses(n))
            .map(|n| format!("params.{n}"));
        let say = |what: String| {
            let message = format!("{what} has no effect with {who} and the other options");
            Warning::new("WARN_UNUSED_OPTION", message)
        };
        options.chain(params).map(say).collect()
    }

    /// Returns a warning for each option that was asked for and cannot change a drawing that is ready.
    pub fn unused_in_drawing(&self, flags: bool) -> Vec<Warning> {
        let kept = |n: &&String| *n != "stretch" && !picture_names().contains(n);
        let options = self.asked.iter().filter(kept).map(|n| match flags {
            true => format!("--{}", n.replace('_', "-")),
            false => n.clone(),
        });
        let params = self.asked_params.iter().map(|n| format!("params.{n}"));
        let say = |what: String| {
            let message = format!("{what} has no effect in a drawing that is ready");
            Warning::new("WARN_UNUSED_OPTION", message)
        };
        options.chain(params).map(say).collect()
    }

    /// Returns every option with the value in use, ready for `--config`.
    pub fn full(mut self) -> Full {
        let mut params = Params::defaults();
        params.extend(std::mem::take(&mut self.options.params));
        self.options.params = params;
        if self.options.cols.or(self.options.rows).is_none() {
            self.options.cols = Some(charify::DEFAULT_COLS);
        }
        Full {
            options: self.options,
            picture: self.picture,
        }
    }
}

/// Everything that `--config` accepts.
#[derive(Serialize)]
pub struct Full {
    #[serde(flatten)]
    options: Options,
    #[serde(flatten)]
    picture: PictureStyle,
}

fn read_json(config: &str) -> Result<Map<String, Value>> {
    let inline = config.trim_start().starts_with('{');
    let (text, place) = match inline {
        true => (config.to_string(), "--config".to_string()),
        false => {
            let failed = |e| invalid(format!("could not read the configuration {config}: {e}"));
            (
                fs::read_to_string(config).map_err(failed)?,
                config.to_string(),
            )
        }
    };
    // a file saved by some editors begins with an invisible mark
    let text = text.trim_start_matches('\u{FEFF}');
    match serde_json::from_str(text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(invalid(format!(
            "{place} must be a JSON object, as in {{\"cols\": 60}}"
        ))),
        Err(e) => Err(invalid(format!("{place} is not valid JSON: {e}"))),
    }
}

/// Returns the value of a variable. An empty one counts as not set.
pub fn variable(name: &str) -> Option<String> {
    let value = env::var_os(name)?.to_string_lossy().into_owned();
    (!value.is_empty()).then_some(value)
}

/// Connects the flags of a command to their variables and names them in its help.
pub fn bind(command: Command) -> Command {
    let preview = command.get_name() == "preview";
    command.mut_args(|arg| {
        // preview sets them itself, and refuses them with a clear error
        let arg = match preview && (arg.get_id() == "algo" || arg.get_id() == "color") {
            true => arg.hide(true),
            false => arg,
        };
        let Some((_, name)) = VARIABLES.iter().find(|v| arg.get_id() == v.0) else {
            return arg;
        };
        let help = format!(
            "{} [env: {name}]",
            arg.get_help().cloned().unwrap_or_default()
        );
        let arg = arg.help(help).hide_env(true);
        match variable(name) {
            Some(_) => arg.env(*name),
            None => arg,
        }
    })
}
