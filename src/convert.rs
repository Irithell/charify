//! `charify convert`, and the conversion that the worker shares with it.

use crate::{
    answer::{Answer, Reply},
    config::{Jobs, Settings, Source, picture_names},
};
use charify::*;
use clap::{Args, ValueEnum};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    io::{ErrorKind, Read, Write, stdin},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering::SeqCst},
        mpsc,
    },
    thread,
};

/// Extensions looked for in a directory. A file given by name is recognized by its content instead.
const EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];

#[derive(Args)]
pub struct ConvertArgs {
    #[arg(hide = true)]
    targets: Vec<PathBuf>,
    /// What each drawing brings; separate several with commas
    #[arg(
        long,
        value_enum,
        value_delimiter = ',',
        default_value = "text",
        help_heading = "Output"
    )]
    format: Vec<Part>,
    /// Frames of an animation to return [default: all in gif, webp, and html; first in the others]
    #[arg(long, value_enum, help_heading = "Output")]
    frames: Option<Which>,
    /// Return only this frame, counting from 1
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..), help_heading = "Output")]
    frame: Option<u32>,
    /// Number of colors in ansi [default: 24bit]
    #[arg(long, value_enum, help_heading = "Output")]
    colors: Option<Colors>,
    /// Write the drawing to a .txt, .ans, .html, .json, .png, .gif, or .webp file
    #[arg(long, value_name = "FILE", help_heading = "Output")]
    out: Option<PathBuf>,
    /// Replace the --out file if it exists
    #[arg(long, requires = "out", help_heading = "Output")]
    overwrite: bool,
    /// HTML: only the part to place in another page
    #[arg(long, help_heading = "Output")]
    fragment: bool,
    /// HTML: put the font inside the page, so it looks the same on every computer
    #[arg(long, help_heading = "Output")]
    embed_font: bool,
    /// HTML: description for screen readers
    #[arg(long, value_name = "TEXT", help_heading = "Output")]
    alt: Option<String>,
    /// Include subdirectories
    #[arg(long, help_heading = "Output")]
    recursive: bool,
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
}

#[derive(Args)]
pub struct ConfigArgs {
    /// Write the configuration to this file
    #[arg(long, value_name = "FILE", help_heading = "Output")]
    out: Option<PathBuf>,
    /// Replace the --out file if it exists
    #[arg(long, requires = "out", help_heading = "Output")]
    overwrite: bool,
    #[command(flatten)]
    pub options: Options,
    #[command(flatten)]
    pub picture: PictureStyle,
    #[command(flatten)]
    pub source: Source,
}

/// Frames asked for by name.
#[derive(Clone, Copy, Deserialize, PartialEq, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Which {
    First,
    All,
}

/// Options that change how the drawing is written, not how it is drawn.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Style {
    pub colors: Option<Colors>,
    pub copy: bool,
    pub fragment: bool,
    pub alt: Option<String>,
    pub embed_font: bool,
}

/// A finished conversion.
pub struct Drawn {
    data: Data,
    image: Option<(Format, Picture)>,
    warnings: Vec<Warning>,
}

impl Drawn {
    /// Returns the content of the response, with the image as base64.
    pub fn reply(self) -> (Reply, Vec<Warning>) {
        let mut data = self.data;
        data.image = self.image.map(|(format, image)| ImageData {
            format,
            width: image.width,
            height: image.height,
            frames: data.frames.len(),
            base64: base64::encode(&image.bytes),
        });
        (Reply::Drawing(Box::new(data)), self.warnings)
    }
}

/// Everything a conversion needs besides the image.
pub struct Job {
    pub settings: Settings,
    pub parts: Vec<Part>,
    pub style: Style,
    /// Without it, all of them when every format can move, and the first one otherwise.
    pub frames: Option<Which>,
    /// Only this frame, counting from 1.
    pub only: Option<u32>,
    /// Whether the options came from flags, for the messages.
    pub flags: bool,
    pub limits: Limits,
    pub timeout_ms: u64,
    /// Most frames drawn at the same time, counting the ones of other images.
    pub concurrency: usize,
}

fn format_of(part: Part) -> Option<Format> {
    match part {
        Part::Png => Some(Format::Png),
        Part::Gif => Some(Format::Gif),
        Part::Webp => Some(Format::Webp),
        _ => None,
    }
}

impl Job {
    /// Refuses options that no image could make work, and prepares the ones that depend on others.
    pub fn check(mut self) -> Result<Self> {
        self.settings.check()?;
        let options = &self.settings.options;
        let method = find(&options.algo)?;
        let has = |p: Part| self.parts.contains(&p);
        if self.parts.is_empty() {
            return Err(Error::new(Code::InvalidRequest, "no format was given"));
        }
        let images: Vec<_> = self.parts.iter().filter_map(|p| format_of(*p)).collect();
        let pictures = picture_names();
        let asked = |name: &str| self.settings.asked.iter().any(|a| a == name);
        let lost = pictures
            .iter()
            .find(|name| images.is_empty() && asked(name));
        let style = &self.style;
        let problem = if style.colors.is_some() && !has(Part::Ansi) {
            "colors only applies to the ansi format"
        } else if style.copy && !has(Part::Text) {
            "copy only applies to the text format"
        } else if (style.fragment || style.embed_font || style.alt.is_some()) && !has(Part::Html) {
            "fragment, embed_font, and alt only apply to the html format"
        } else if self.only.is_some() && self.frames == Some(Which::All) {
            "frame and frames all exclude each other"
        } else if images.len() > 1 {
            "only one of png, gif, and webp can be asked for at a time"
        } else if has(Part::Png) && self.frames == Some(Which::All) {
            "png holds one frame; use gif or webp"
        } else if let Some(name) = lost {
            return Err(incompatible(format!(
                "{name} only applies to the png, gif, and webp formats"
            )));
        } else {
            for (part, feature) in [
                (Part::Text, Feature::Text),
                (Part::Ansi, Feature::Ansi),
                (Part::Cells, Feature::Cells),
            ] {
                if has(part) {
                    method.require(feature)?;
                }
            }
            if method.is_proportional() {
                self.settings.options.cell_height = 2.0; // the shape of its letters
            }
            let moves = |p: &Part| matches!(p, Part::Gif | Part::Webp | Part::Html);
            if self.frames.is_none() && self.parts.iter().all(moves) {
                self.frames = Some(Which::All);
            }
            if let (false, Some(light)) = (
                images.is_empty(),
                self.settings.picture.background.is_light(),
            ) {
                self.settings.options.light = light;
            }
            return Ok(self);
        };
        Err(incompatible(problem))
    }

    /// Reads and draws one image. `read` runs inside the time limit.
    ///
    /// A file made to break a decoder becomes an error here instead of ending the program.
    pub fn run(&self, read: impl FnOnce(&Limits) -> Result<Vec<u8>>) -> Result<Drawn> {
        let limits = Limits {
            deadline: deadline(self.timeout_ms),
            ..self.limits.clone()
        };
        let work = || self.draw(read(&limits)?, &limits);
        catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| {
            Err(Error::new(
                Code::DecodeFailed,
                "internal failure while reading or drawing this file",
            ))
        })
    }

    fn draw(&self, bytes: Vec<u8>, limits: &Limits) -> Result<Drawn> {
        let options = &self.settings.options;
        if is_drawing(&bytes) {
            let (grids, mut warnings) = read_drawing(&bytes, limits, options)?;
            let grids = self.choose(grids)?;
            let method = grids[0].method;
            warnings.extend(method.font_warning());
            let colored = grids.iter().any(|g| {
                let mut letters = g.lines.iter().flatten().map(|l| &l.cell);
                letters.any(|c| c.fg.is_some()) || g.cells.iter().any(|c| c.fg.is_some())
            });
            if colored {
                self.check_ink("this one has colors")?;
            }
            let html = self.html(&grids);
            let unused = self.settings.unused_in_drawing(self.flags);
            return self.write(&grids, html, warnings, unused, limits);
        }
        if options.color != ColorFrom::None {
            self.check_ink("add color none")?;
        }
        let draw = |options: Options| self.grids(options, &bytes, limits);
        // the page has lines of another height, so it is drawn apart
        let method = find(&options.algo)?;
        let page = match self.parts.contains(&Part::Html) {
            true => Some(draw(Options {
                cell_height: match method.is_proportional() {
                    true => options.cell_height,
                    false => HTML_CELL_HEIGHT,
                },
                ..options.clone()
            })?),
            false => None,
        };
        let html = page.as_ref().and_then(|p| self.html(&p.0));
        let (grids, warnings) = match page {
            Some(page) if self.parts.iter().all(|p| *p == Part::Html) => page,
            _ => draw(options.clone())?,
        };
        let unused = self.settings.unused(self.flags);
        self.write(&grids, html, warnings, unused, limits)
    }

    fn check_ink(&self, why: &str) -> Result<()> {
        if !self.settings.asked.iter().any(|a| a == "ink") {
            return Ok(());
        }
        let message = format!("ink is the color of a drawing without colors; {why}");
        Err(incompatible(message))
    }

    fn html(&self, grids: &[Grid]) -> Option<String> {
        let Style {
            fragment,
            alt,
            embed_font,
            ..
        } = &self.style;
        let asked = self.parts.contains(&Part::Html);
        asked.then(|| html(grids, *fragment, alt.as_deref(), *embed_font))
    }

    /// Writes the drawing in every format that was asked for.
    fn write(
        &self,
        grids: &[Grid],
        html: Option<String>,
        mut warnings: Vec<Warning>,
        unused: Vec<Warning>,
        limits: &Limits,
    ) -> Result<Drawn> {
        let style = &self.style;
        let colors = style.colors.unwrap_or(Colors::Rgb);
        let mut data = json(grids, &self.parts, colors, style.copy)?;
        data.html = html;
        let format = self.parts.iter().find_map(|p| format_of(*p));
        let image = format.map(|format| {
            let (style, stretch) = (&self.settings.picture, self.settings.options.stretch);
            Ok((format, picture(grids, format, style, stretch, limits)?))
        });
        // images and pages with the font inside need nothing from the computer
        let has_font = |p: &Part| format_of(*p).is_some() || *p == Part::Html && style.embed_font;
        if self.parts.iter().all(has_font) {
            warnings.retain(|w| w.code != "WARN_FONT_NEEDED");
        }
        if self.parts.contains(&Part::Text) {
            warnings.extend(font_warning(grids[0].method));
        }
        warnings.extend(unused);
        Ok(Drawn {
            data,
            image: image.transpose()?,
            warnings,
        })
    }

    /// Returns the frames that were asked for, from the ones of a drawing that is ready.
    fn choose(&self, mut grids: Vec<Grid>) -> Result<Vec<Grid>> {
        match (self.only, self.frames) {
            (Some(n), _) => {
                let n = check_frame(n, grids.len() as u32)? as usize;
                return Ok(vec![grids.swap_remove(n - 1)]);
            }
            (None, None | Some(Which::First)) => grids.truncate(1),
            (None, Some(Which::All)) => {}
        }
        Ok(grids)
    }

    fn grids(
        &self,
        options: Options,
        bytes: &[u8],
        limits: &Limits,
    ) -> Result<(Vec<Grid>, Vec<Warning>)> {
        let mut conv = Converter::new(options)?;
        conv.stop_at(limits.deadline);
        let frames = open_bytes(bytes.to_vec(), limits, &self.settings.options)?;
        let mut warnings = frames.warnings.clone();
        let wanted = match (self.only, self.frames) {
            (Some(n), _) => check_frame(n, frames.total())?,
            (None, None | Some(Which::First)) => 1,
            (None, Some(Which::All)) => frames.total(),
        };
        let mut grids = conv.convert_all(frames.take(wanted as usize), self.concurrency)?;
        if self.only.is_some() {
            // earlier frames set the levels and the memory of this one, so they were drawn too
            grids.drain(..grids.len().saturating_sub(1));
        }
        limits.check_time()?;
        warnings.extend(conv.warnings());
        Ok((grids, warnings))
    }
}

/// Returns a warning when the text of a method only lines up in some fonts.
pub fn font_warning(method: &Method) -> Option<Warning> {
    method.is_proportional().then(|| {
        let message = format!(
            "{} only lines up in Saitamaar, MS PGothic, or another font with the same widths",
            method.name
        );
        Warning::new("WARN_PROPORTIONAL_FONT", message)
    })
}

/// Returns `n` if the image has that many frames.
pub fn check_frame(n: u32, total: u32) -> Result<u32> {
    if n > total {
        let message = format!("frame {n} does not exist; the file has {total}");
        return Err(Error::new(Code::InvalidConfig, message));
    }
    Ok(n)
}

pub fn incompatible(message: impl Into<String>) -> Error {
    Error::new(Code::Incompatible, message)
}

/// Reads a file, or stdin when the path is `-`, up to one byte over the limit.
pub fn read_input(file: &Path, limits: &Limits) -> Result<Vec<u8>> {
    if file.as_os_str() != "-" {
        return read_file(file, limits);
    }
    let mut bytes = Vec::new();
    let most = limits.bytes().saturating_add(1);
    stdin()
        .take(most)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::new(Code::InvalidInput, format!("could not read stdin: {e}")))?;
    Ok(bytes)
}

pub fn missing_image() -> Error {
    Error::new(Code::InvalidInput, "missing image path or '-' for stdin")
}

/// Writes the options in use, or returns them.
pub fn config(args: &ConfigArgs, settings: Settings) -> Result<Reply> {
    settings.check()?;
    let full = settings.full();
    let Some(path) = &args.out else {
        return Ok(Reply::Config(Box::new(full)));
    };
    let mut text = serde_json::to_vec_pretty(&full).expect("options are always valid JSON");
    text.push(b'\n');
    save(path, &text, args.overwrite)?;
    Ok(Reply::File(Saved {
        path: path.display().to_string(),
        format: "json",
        bytes: text.len(),
        size: None,
    }))
}

/// Runs the command. Returns `false` when a batch had failures, which were already reported line by line.
///
/// `chose_format` tells whether the format was given in the command line.
pub fn run(
    args: ConvertArgs,
    settings: Settings,
    chose_format: bool,
    pretty: bool,
) -> Result<bool> {
    let first = args.targets.first().ok_or_else(missing_image)?;
    let batch = args.targets.len() > 1 || first.is_dir();
    let mut job = Job {
        settings,
        parts: args.format,
        style: Style {
            colors: args.colors,
            copy: false,
            fragment: args.fragment,
            alt: args.alt,
            embed_font: args.embed_font,
        },
        frames: args.frames,
        only: args.frame,
        flags: true,
        limits: args.limits,
        timeout_ms: args.jobs.timeout_ms(),
        concurrency: args.jobs.concurrency(),
    };
    let file = match &args.out {
        Some(_) if batch => return Err(incompatible("--out takes a single image")),
        Some(out) => Some((out, FileKind::of(out, &mut job, chose_format)?)),
        None => None,
    };
    let color = |name: &String| name == "color" || name == "raw_color";
    if job.settings.asked.iter().any(color) && job.parts == [Part::Text] {
        return Err(incompatible(
            "text has no color; drop --color and --raw-color or use another format",
        ));
    }
    let job = job.check()?;
    if batch {
        let files = expand(&args.targets, args.recursive)?;
        return Ok(run_batch(&job, &files, args.jobs.concurrency()));
    }
    let drawn = job.run(|limits| read_input(first, limits))?;
    let answer = match file {
        Some((path, kind)) => {
            let bytes = kind.content(&drawn);
            save(path, &bytes, args.overwrite)?;
            let saved = Saved {
                path: path.display().to_string(),
                format: kind.name(),
                bytes: bytes.len(),
                size: Some(Size {
                    cols: drawn.data.cols,
                    rows: drawn.data.rows,
                    frames: drawn.data.frames.len(),
                    width: drawn.image.as_ref().map(|i| i.1.width),
                    height: drawn.image.as_ref().map(|i| i.1.height),
                }),
            };
            (Reply::File(saved), drawn.warnings)
        }
        None => drawn.reply(),
    };
    // a reader that closed early already has what it wanted
    let _ = Answer::new(Ok(answer)).write(pretty);
    Ok(true)
}

impl Saved {
    pub fn font(path: &Path, bytes: usize) -> Self {
        Self {
            path: path.display().to_string(),
            format: "ttf",
            bytes,
            size: None,
        }
    }
}

/// What the response tells about a file that was written.
#[derive(Serialize)]
pub struct Saved {
    path: String,
    format: &'static str,
    bytes: usize,
    #[serde(flatten)]
    size: Option<Size>,
}

#[derive(Serialize)]
struct Size {
    cols: usize,
    rows: usize,
    frames: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    height: Option<u32>,
}

/// What an `--out` file holds, chosen by its extension.
#[derive(Clone, Copy, PartialEq)]
enum FileKind {
    One(Part),
    Json,
}

impl FileKind {
    /// Reads the extension and sets the formats that `job` needs for it.
    fn of(out: &Path, job: &mut Job, chose_format: bool) -> Result<Self> {
        let end = out
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let part = match end.as_str() {
            "json" => {
                if !chose_format {
                    job.parts = vec![Part::Cells];
                }
                // the file is the drawing kept for later, so it has all of it
                if job.parts == [Part::Cells] && job.only.is_none() {
                    job.frames = job.frames.or(Some(Which::All));
                }
                return Ok(Self::Json);
            }
            "txt" => Part::Text,
            "ans" => Part::Ansi,
            "html" | "htm" => Part::Html,
            "png" => Part::Png,
            "gif" => Part::Gif,
            "webp" => Part::Webp,
            _ => {
                let message = "--out must end in .txt, .ans, .html, .json, .png, .gif, or .webp";
                return Err(Error::new(Code::InvalidConfig, message));
            }
        };
        if chose_format && job.parts != [part] {
            return Err(incompatible(format!(
                "--format does not match a .{end} file"
            )));
        }
        if matches!(part, Part::Text | Part::Ansi) && job.frames == Some(Which::All) {
            return Err(incompatible(format!(
                "a .{end} file holds one frame; use --frame or another kind of file"
            )));
        }
        job.parts = vec![part];
        Ok(Self::One(part))
    }

    fn name(self) -> &'static str {
        match self {
            Self::One(Part::Text) => "text",
            Self::One(Part::Ansi) => "ansi",
            Self::One(Part::Html) => "html",
            Self::One(Part::Png) => "png",
            Self::One(Part::Gif) => "gif",
            Self::One(Part::Webp) => "webp",
            Self::One(Part::Cells) | Self::Json => "json",
        }
    }

    fn content(self, drawn: &Drawn) -> Vec<u8> {
        let (data, frame) = (&drawn.data, &drawn.data.frames[0]);
        let text = match self {
            Self::One(Part::Text) => frame.text.clone(),
            Self::One(Part::Ansi) => frame.ansi.clone(),
            Self::One(Part::Html) => data.html.clone(),
            Self::One(Part::Cells) | Self::Json => serde_json::to_string(data).ok(),
            Self::One(Part::Png | Part::Gif | Part::Webp) => {
                let image = drawn.image.as_ref().map(|i| i.1.bytes.clone());
                return image.expect("the format was asked for in `of`");
            }
        };
        (text.expect("the format was asked for in `of`") + "\n").into_bytes()
    }
}

pub fn save(path: &Path, bytes: &[u8], overwrite: bool) -> Result<()> {
    let mut open = OpenOptions::new();
    open.write(true);
    if overwrite {
        open.create(true).truncate(true);
    } else {
        open.create_new(true);
    }
    open.open(path)
        .and_then(|mut f| f.write_all(bytes))
        .map_err(|e| {
            let message = match e.kind() {
                ErrorKind::AlreadyExists => format!(
                    "{} already exists; use --overwrite to replace it",
                    path.display()
                ),
                _ => format!("could not write {}: {e}", path.display()),
            };
            Error::new(Code::OutputFailed, message)
        })
}

/// Turns directories into their images, in alphabetical order. Other paths pass through, so a missing file
/// becomes its own error line instead of ending the batch.
fn expand(targets: &[PathBuf], recursive: bool) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for target in targets {
        if target.as_os_str() == "-" {
            let message = "'-' (stdin) cannot be combined with other targets";
            return Err(Error::new(Code::InvalidRequest, message));
        }
        match target.is_dir() {
            true => list(target, recursive, &mut files)?,
            false => files.push(target.clone()),
        }
    }
    if files.is_empty() {
        return Err(Error::new(
            Code::InvalidInput,
            "no supported image files found",
        ));
    }
    Ok(files)
}

fn list(dir: &Path, recursive: bool, files: &mut Vec<PathBuf>) -> Result<()> {
    let failed = |e| {
        Error::new(
            Code::InvalidInput,
            format!("could not read directory {}: {e}", dir.display()),
        )
    };
    let entries = dir
        .read_dir()
        .map_err(failed)?
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(failed)?;
    let mut entries: Vec<_> = entries
        .into_iter()
        .map(|e| (e.path(), e.file_type()))
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, kind) in entries {
        // a linked directory is not followed: it could lead back here
        if kind.map_err(failed)?.is_dir() {
            if recursive {
                list(&path, recursive, files)?;
            }
            continue;
        }
        let end = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        if EXTENSIONS.contains(&end.as_str()) && path.is_file() {
            files.push(path);
        }
    }
    Ok(())
}

/// Writes one JSON line per file, in input order, and returns whether every file succeeded.
fn run_batch(job: &Job, files: &[PathBuf], workers: usize) -> bool {
    let next = AtomicUsize::new(0);
    let (sender, results) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..workers.min(files.len()) {
            let (sender, next) = (sender.clone(), &next);
            scope.spawn(move || {
                while let i = next.fetch_add(1, SeqCst)
                    && let Some(file) = files.get(i)
                {
                    let result = job.run(|limits| read_file(file, limits));
                    let mut answer = Answer::new(result.map(Drawn::reply));
                    answer.file = Some(file.display().to_string());
                    if sender.send((i, answer)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(sender);
        let (mut waiting, mut turn, mut all_ok) = (BTreeMap::new(), 0, true);
        for (i, answer) in results {
            waiting.insert(i, answer);
            while let Some(answer) = waiting.remove(&turn) {
                all_ok &= answer.is_ok();
                if answer.write(false).is_err() {
                    // nobody is reading anymore
                    next.store(files.len(), SeqCst);
                    return all_ok;
                }
                turn += 1;
            }
        }
        all_ok
    })
}
