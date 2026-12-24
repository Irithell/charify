//! `charify worker`: one JSON request per line in, one JSON response per line out.

use crate::{
    answer::{Answer, Reply},
    config::{Jobs, Settings, Source},
    convert::{Drawn, Job, Style, Which},
    info,
};
use charify::*;
use clap::Args;
use serde::Deserialize;
use serde_json::{Map, Value, json as value};
#[cfg(unix)]
use std::time::{Duration, Instant};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Stdin, stdin},
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    thread,
};

/// Room for the rest of a request besides the image, the same as in sonik.
const REQUEST_ROOM: u64 = 4096;

#[derive(Args)]
pub struct WorkerArgs {
    #[command(flatten)]
    pub options: Options,
    #[command(flatten)]
    pub picture: PictureStyle,
    #[command(flatten)]
    pub source: Source,
    #[command(flatten)]
    limits: Limits,
    #[command(flatten)]
    jobs: Jobs,
    /// Wait for running requests after SIGINT or SIGTERM, in milliseconds; 0 waits for all of them
    #[arg(
        long,
        value_name = "MS",
        default_value_t = 10_000,
        help_heading = "Limits"
    )]
    shutdown_timeout_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    #[serde(rename = "id")]
    _id: Option<Value>,
    op: String,
    file_path: Option<PathBuf>,
    image_base64: Option<String>,
    formats: Option<Vec<Part>>,
    #[serde(default)]
    options: Map<String, Value>,
    frames: Option<Which>,
}

/// Names of the fields of [`Style`], which come together with the drawing options.
const STYLE_NAMES: [&str; 5] = ["colors", "copy", "fragment", "alt", "embed_font"];

struct Shared {
    args: WorkerArgs,
    /// Options given when the worker was opened.
    defaults: Settings,
    /// `None` after the end of the input, so that one Ctrl+D is enough for all threads.
    input: Mutex<Option<BufReader<Stdin>>>,
    /// Requests without a response yet, by order of arrival, with their `id`.
    pending: Mutex<(u64, HashMap<u64, Option<Value>>)>,
    closing: AtomicBool,
    /// Some request got `ERR_SHUTTING_DOWN`.
    refused: AtomicBool,
}

/// Locks even if another thread failed while holding it: the data stays valid between steps.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    /// Reads the next line, or returns `None` when there is nothing else to do.
    fn next_line(&self) -> Result<Option<Line>> {
        let mut input = lock(&self.input);
        let Some(reader) = input.as_mut().filter(|_| !self.closing.load(SeqCst)) else {
            return Ok(None);
        };
        let line = read_line(reader, self.line_limit())
            .map_err(|e| Error::new(Code::InvalidInput, format!("could not read stdin: {e}")))?;
        if line.is_none() {
            *input = None;
        }
        Ok(line)
    }

    /// Base64 takes 4 bytes for each 3 of the image.
    fn line_limit(&self) -> u64 {
        match self.args.limits.bytes() {
            u64::MAX => u64::MAX,
            most => most.saturating_mul(4) / 3 + REQUEST_ROOM,
        }
    }

    fn begin(&self, id: Option<Value>) -> u64 {
        let mut pending = lock(&self.pending);
        pending.0 += 1;
        let ticket = pending.0;
        pending.1.insert(ticket, id);
        ticket
    }

    /// Sends the response, unless the request was already refused because the worker is closing.
    fn finish(&self, ticket: u64, mut answer: Answer) {
        // the lock is kept while writing, so the program does not leave in the middle of a line
        let mut pending = lock(&self.pending);
        let Some(id) = pending.1.remove(&ticket) else {
            return;
        };
        answer.id = id;
        if answer.write(false).is_err() {
            // nobody is listening anymore
            std::process::exit(1);
        }
    }

    fn refuse(&self, ticket: u64) {
        self.refused.store(true, SeqCst);
        let e = Error::new(
            Code::ShuttingDown,
            "the worker is closing; send the request again later",
        );
        self.finish(ticket, Answer::new(Err(e)));
    }
}

#[cfg(unix)]
impl Shared {
    /// Answers what was already read, waits for what is running, and leaves with the exit code.
    fn close(&self) -> ! {
        // a lock that is taken means a thread waiting for a line, and then nothing is left in the buffer
        if let Ok(mut input) = self.input.try_lock()
            && let Some(reader) = input.as_mut()
        {
            while reader.buffer().contains(&b'\n') {
                let Ok(Some(line)) = read_line(reader, self.line_limit()) else {
                    break;
                };
                if let Line::Text(text) = line
                    && !text.trim_ascii().is_empty()
                {
                    let request: Option<Value> = serde_json::from_slice(&text).ok();
                    self.refuse(self.begin(request.and_then(|r| r.get("id").cloned())));
                }
            }
        }
        let end = deadline(self.args.shutdown_timeout_ms);
        while !lock(&self.pending).1.is_empty() && end.is_none_or(|end| Instant::now() < end) {
            thread::sleep(Duration::from_millis(10));
        }
        self.refuse_all();
        std::process::exit(self.refused.load(SeqCst) as i32)
    }

    fn refuse_all(&self) {
        let tickets: Vec<_> = lock(&self.pending).1.keys().copied().collect();
        for ticket in tickets {
            self.refuse(ticket);
        }
    }
}

/// Runs until the end of the input or a signal.
pub fn run(args: WorkerArgs, defaults: Settings) -> Result<bool> {
    // a bad default is told now, not in every response
    defaults.check()?;
    let threads = args.jobs.concurrency();
    let shared = Arc::new(Shared {
        args,
        defaults,
        input: Mutex::new(Some(BufReader::new(stdin()))),
        pending: Mutex::default(),
        closing: AtomicBool::new(false),
        refused: AtomicBool::new(false),
    });
    stop_on_signal(shared.clone())?;
    // each thread takes one line at a time, so nothing piles up in memory
    let serve = |_| {
        let shared = shared.clone();
        thread::spawn(move || serve(&shared))
    };
    let threads: Vec<_> = (0..threads).map(serve).collect();
    let mut result = Ok(true);
    for t in threads {
        if let Ok(Err(e)) = t.join() {
            result = Err(e);
        }
    }
    while shared.closing.load(SeqCst) {
        // the thread that got the signal ends the program
        thread::park();
    }
    result
}

/// First signal: stops reading, finishes the running requests, and leaves. Second: leaves now.
#[cfg(unix)]
fn stop_on_signal(shared: Arc<Shared>) -> Result<()> {
    use signal_hook::{consts::*, iterator::Signals};
    let mut signals = Signals::new([SIGINT, SIGTERM]).map_err(|e| {
        Error::new(
            Code::InvalidInput,
            format!("could not listen to signals: {e}"),
        )
    })?;
    thread::spawn(move || {
        signals.forever().next();
        shared.closing.store(true, SeqCst);
        let hurried = shared.clone();
        thread::spawn(move || {
            signals.forever().next();
            hurried.refuse_all();
            std::process::exit(1);
        });
        shared.close()
    });
    Ok(())
}

#[cfg(not(unix))]
fn stop_on_signal(_: Arc<Shared>) -> Result<()> {
    Ok(())
}

fn serve(shared: &Shared) -> Result<()> {
    while let Some(line) = shared.next_line()? {
        let request: Result<Value> = match line {
            Line::Text(text) if text.trim_ascii().is_empty() => continue,
            Line::Text(text) => serde_json::from_slice(&text).map_err(malformed),
            Line::TooLong => {
                let message = format!("the request is longer than {} bytes", shared.line_limit());
                Err(Error::new(Code::InvalidInput, message))
            }
        };
        let id = request.as_ref().ok().and_then(|r| r.get("id").cloned());
        let ticket = shared.begin(id);
        // the signal may have come while this thread waited for the line
        if shared.closing.load(SeqCst) {
            shared.refuse(ticket);
            continue;
        }
        let read = request.and_then(|r| Request::deserialize(r).map_err(malformed));
        shared.finish(ticket, Answer::new(read.and_then(|r| handle(shared, r))));
    }
    Ok(())
}

fn malformed(e: serde_json::Error) -> Error {
    Error::new(Code::InvalidRequest, format!("malformed request: {e}"))
}

fn handle(shared: &Shared, request: Request) -> Result<(Reply, Vec<Warning>)> {
    let plain = match request.op.as_str() {
        "convert" => {
            return convert(shared, request).map(Drawn::reply);
        }
        "ping" => value!({"pong": true}),
        "version" => info::version(),
        "methods" => return Ok((info::method_list(), Vec::new())),
        op => {
            let message = format!("unknown op \"{op}\"; use convert, methods, version, or ping");
            return Err(Error::new(Code::InvalidRequest, message));
        }
    };
    Ok((Reply::Plain(plain), Vec::new()))
}

fn convert(shared: &Shared, request: Request) -> Result<Drawn> {
    let (settings, style) = read_options(&shared.defaults, request.options)?;
    let job = Job {
        settings,
        parts: request.formats.unwrap_or_else(|| vec![Part::Text]),
        style,
        frames: request.frames,
        only: None,
        flags: false,
        limits: shared.args.limits.clone(),
        timeout_ms: shared.args.jobs.timeout_ms(),
        concurrency: shared.args.jobs.concurrency(),
    };
    let job = job.check()?;
    match (request.file_path, request.image_base64) {
        (Some(path), None) => job.run(|limits| read_file(&path, limits)),
        (None, Some(text)) => job.run(|_| {
            base64::decode(&text)
                .ok_or_else(|| Error::new(Code::InvalidInput, "image_base64 is not valid base64"))
        }),
        _ => {
            let message = "convert requires either file_path or image_base64";
            Err(Error::new(Code::InvalidInput, message))
        }
    }
}

/// Returns the options of a request: its own over the defaults of the worker.
fn read_options(defaults: &Settings, given: Map<String, Value>) -> Result<(Settings, Style)> {
    let bad = |e: serde_json::Error| Error::new(Code::InvalidConfig, format!("options: {e}"));
    let (style, given): (Map<_, _>, Map<_, _>) = given
        .into_iter()
        .partition(|(name, _)| STYLE_NAMES.contains(&name.as_str()));
    let mut settings = defaults.clone();
    settings.asked = given
        .keys()
        .filter(|name| *name != "params")
        .cloned()
        .collect();
    settings.asked_params = match given.get("params") {
        Some(Value::Object(params)) => params.keys().cloned().collect(),
        _ => Vec::new(),
    };
    settings.put("options", given)?;
    let style = serde_json::from_value(Value::Object(style)).map_err(bad)?;
    Ok((settings, style))
}

enum Line {
    Text(Vec<u8>),
    TooLong,
}

/// Reads one line, or returns `None` at the end. A line over the limit is read to its end without being stored.
fn read_line(input: &mut impl BufRead, limit: u64) -> std::io::Result<Option<Line>> {
    let mut line = Vec::new();
    if input.by_ref().take(limit).read_until(b'\n', &mut line)? == 0 {
        return Ok(None);
    }
    if line.len() as u64 == limit && line.last() != Some(&b'\n') {
        input.skip_until(b'\n')?;
        return Ok(Some(Line::TooLong));
    }
    Ok(Some(Line::Text(line)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_does_not_hide_the_next_one() {
        let mut input = &b"12345678\nok\n"[..];
        assert!(matches!(read_line(&mut input, 4), Ok(Some(Line::TooLong))));
        assert!(matches!(read_line(&mut input, 4), Ok(Some(Line::Text(t))) if t == b"ok\n"));
        assert!(matches!(read_line(&mut input, 4), Ok(None)));
    }

    #[test]
    fn unknown_options_are_refused() {
        let defaults = Settings {
            options: Options::default(),
            picture: PictureStyle::default(),
            asked: Vec::new(),
            asked_params: Vec::new(),
        };
        let read = |v: Value| read_options(&defaults, v.as_object().unwrap().clone());
        let (settings, style) = read(value!({"cols": 12, "copy": true, "width": 90}))
            .ok()
            .unwrap();
        assert_eq!(
            (settings.options.cols, settings.picture.width),
            (Some(12), Some(90))
        );
        assert!(style.copy);
        let said = |v: Value| read(v).err().unwrap().message;
        assert_eq!(
            said(value!({"colz": 12})),
            "options has no \"colz\"; did you mean \"cols\"?"
        );
        assert!(said(value!({"cols": "a"})).starts_with("options.cols: invalid type"));
    }

    #[test]
    fn a_new_size_drops_the_old_pair() {
        let mut settings = Settings {
            options: Options::default(),
            picture: PictureStyle::default(),
            asked: Vec::new(),
            asked_params: Vec::new(),
        };
        let mut put = |v: Value| {
            settings
                .put("config", v.as_object().unwrap().clone())
                .unwrap();
            (settings.options.cols, settings.options.rows)
        };
        assert_eq!(put(value!({"cols": 60, "rows": 9})), (Some(60), Some(9)));
        assert_eq!(put(value!({"rows": 20})), (None, Some(20)));
        assert_eq!(put(value!({"light": true})), (None, Some(20)));
    }
}
