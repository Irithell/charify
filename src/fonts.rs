//! `charify font`: the font with the symbols of the block methods, for terminals that have none.
//!
//! On Linux a font that is only installed may be the last one that fontconfig looks at. A rule asks for it earlier, but
//! each terminal may read its own folder, so the program only writes the file and the person chooses where it goes.

use crate::{
    answer::Reply,
    config::variable,
    convert::{Saved, save},
};
use ab_glyph::{Font, FontVec};
use charify::{Code, Error, Result, SYMBOL_FONT, Warning};
use clap::{Args, ValueEnum};
use serde_json::{Value, json};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const FILE: &str = "charify-symbols.ttf";
const FAMILY: &str = "Charify Symbols";
const RULE: &str = "60-charify-symbols.conf";
/// Tells the rule of this program from a file that someone else wrote.
const MARK: &str = "<!-- Written by charify font ";
const LINUX: bool = !cfg!(any(windows, target_os = "macos"));

#[derive(Args)]
pub struct FontArgs {
    #[arg(hide = true)]
    action: Option<Action>,
    #[arg(hide = true)]
    dir: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Action {
    Install,
    Path,
    Remove,
    Export,
}

/// Returns where the fonts of the person stay. Windows needs more than a file in a folder.
fn folder() -> Option<PathBuf> {
    let home = || variable("HOME").map(PathBuf::from);
    if cfg!(windows) {
        None
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Fonts"))
    } else {
        let data = variable("XDG_DATA_HOME").map(PathBuf::from);
        let data = data.or_else(|| home().map(|h| h.join(".local/share")));
        data.map(|d| d.join("fonts"))
    }
}

/// Returns where the rule stays for the programs of the system. Earlier versions wrote it there.
fn rule_file() -> Option<PathBuf> {
    let home = || variable("HOME").map(|h| Path::new(&h).join(".config"));
    let config = variable("XDG_CONFIG_HOME").map(PathBuf::from).or_else(home);
    let config = config.filter(|_| LINUX)?;
    Some(config.join("fontconfig/conf.d").join(RULE))
}

pub fn run(args: &FontArgs) -> Result<(Reply, Vec<Warning>)> {
    let (action, dir) = match (args.action, &args.dir) {
        (Some(Action::Export), Some(dir)) => {
            return export(dir).map(|files| (files, Vec::new()));
        }
        (Some(action), None) if action != Action::Export => (action, folder()),
        _ => {
            let message = "usage: charify font install|path|remove, or charify font export <dir>";
            return Err(Error::new(Code::InvalidRequest, message));
        }
    };
    let path = dir.map(|d| d.join(FILE)).ok_or_else(|| {
        let message = "this system has no folder of fonts that the program can use; run charify font export <dir> and open the file to install it";
        Error::new(Code::OutputFailed, message)
    })?;
    let rule = rule_file();
    let mut warnings = Vec::new();
    match action {
        Action::Install => {
            make_folder(&path)?;
            save(&path, SYMBOL_FONT, true)?;
            let saved = Saved::font(&path, SYMBOL_FONT.len());
            return Ok((Reply::File(saved), warnings));
        }
        Action::Remove => {
            if let Some(rule) = &rule {
                match is_foreign(rule) {
                    true => {
                        let message = format!("{} {FOREIGN}", rule.display());
                        warnings.push(Warning::new("WARN_FONT_RULE", message));
                    }
                    false => remove(rule)?,
                }
            }
            remove(&path)?;
        }
        _ => {}
    }
    let reply = Reply::Plain(json!({
        "path": path.display().to_string(),
        "installed": path.is_file(),
        "rule": rule.as_ref().map(|r| r.display().to_string()),
        "rule_installed": rule.as_ref().is_some_and(|r| r.is_file() && !is_foreign(r)),
    }));
    Ok((reply, warnings))
}

const FOREIGN: &str = "was not written by this program, so it stays as it is";

/// Returns whether the file of the rule exists and was not written here.
fn is_foreign(rule: &Path) -> bool {
    match fs::read(rule) {
        Ok(bytes) => !String::from_utf8_lossy(&bytes).contains(MARK),
        Err(e) => e.kind() != ErrorKind::NotFound,
    }
}

fn make_folder(file: &Path) -> Result<()> {
    let dir = file.parent().expect("the path was joined to a folder");
    fs::create_dir_all(dir).map_err(|e| {
        let message = format!("could not create {}: {e}", dir.display());
        Error::new(Code::OutputFailed, message)
    })
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            let message = format!("could not remove {}: {e}", path.display());
            Err(Error::new(Code::OutputFailed, message))
        }
        _ => Ok(()),
    }
}

/// Writes the font and, where there is fontconfig, the rule that makes a terminal prefer it.
fn export(dir: &Path) -> Result<Reply> {
    let mut files = vec![(dir.join(FILE), SYMBOL_FONT.to_vec())];
    let args = ["-f", "%{[]family{%{family}\n}}", ":spacing=100"];
    if let Some(list) = ask("fc-list", &args) {
        let rule = dir.join(RULE);
        if is_foreign(&rule) {
            let message = format!("{} {FOREIGN}", rule.display());
            return Err(Error::new(Code::OutputFailed, message));
        }
        files.push((rule, rule_text(&list).into_bytes()));
    }
    let mut written = Vec::new();
    for (path, bytes) in &files {
        save(path, bytes, true)?;
        written.push(json!({ "path": path.display().to_string(), "bytes": bytes.len() }));
    }
    Ok(Reply::Plain(json!({ "files": written })))
}

/// Returns the rule that puts the font right after each monospaced one. `list` has their names, one in each line.
///
/// It leaves out the generic name "monospace", which is another font inside an isolated program: there this font would
/// become the one of the text, and it has no letters.
fn rule_text(list: &str) -> String {
    let mut names: Vec<_> = list
        .lines()
        .filter(|n| !n.is_empty() && *n != FAMILY)
        .collect();
    names.sort_unstable();
    names.dedup();
    let one = |name: &&str| {
        let name = name
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        format!(
            "<match target=\"pattern\"><test name=\"family\"><string>{name}</string></test>\
             <edit name=\"family\" mode=\"append\" binding=\"strong\"><string>{FAMILY}</string></edit></match>\n"
        )
    };
    let each: String = names.iter().map(one).collect();
    format!(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"fonts.dtd\">\n\
         {MARK}export.\n\
         After any of the monospaced fonts below, a program looks for a missing symbol in {FAMILY} first.\n\
         Copy this file to the folder of fontconfig rules that your terminal reads, and open the terminal again.\n\
         To undo it, delete the file. -->\n<fontconfig>\n{each}</fontconfig>\n"
    )
}

/// Runs a tool of fontconfig. Returns `None` when it is not there or fails.
fn ask(tool: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(tool)
        .args(args)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Returns the font that gives the braille to "monospace", and whether it draws the unlit dots, which hides the drawing.
fn braille() -> Option<Value> {
    let have = ask("fc-list", &["-f", "%{file}\n", ":charset=2801"])?;
    let have: Vec<_> = have.lines().collect();
    let order = ask(
        "fc-match",
        &["-s", "-f", "%{file}\t%{index}\t%{family[0]}\n", "monospace"],
    )?;
    let mut order = order.lines().map(|l| l.splitn(3, '\t').collect::<Vec<_>>());
    let font = order.find(|f| f.len() == 3 && have.contains(&f[0]))?;
    Some(json!({
        "family": font[2],
        "path": font[0],
        "draws_unlit_dots": draws_unlit(font[0], font[1].parse().unwrap_or(0)),
    }))
}

/// Looks at the empty braille letter. Returns `None` for fonts made of fixed pixels.
fn draws_unlit(path: &str, index: u32) -> Option<bool> {
    let font = FontVec::try_from_vec_and_index(fs::read(path).ok()?, index).ok()?;
    let letter = font.glyph_id('\u{2800}');
    Some(letter.0 != 0 && font.outline(letter).is_some_and(|o| !o.curves.is_empty()))
}

/// Returns what `charify doctor` tells: whether the font is there, and the symbols that no font has, or `null` when the
/// system has no `fc-list` to ask.
pub fn report() -> Value {
    let path = folder().map(|d| d.join(FILE));
    let lacks = |code: &str| -> Option<bool> {
        let found = ask("fc-list", &[&format!(":charset={code}"), "file"])?;
        Some(found.is_empty())
    };
    let samples = [
        ("braille", "28ff"),
        ("quadrants", "259f"),
        ("sextants", "1fb00"),
        ("wedges", "1fb3c"),
        ("octants", "1cd00"),
        ("sextants-separated", "1ce51"),
        ("katakana", "ff71"),
    ];
    let missing = samples
        .iter()
        .map(|(name, code)| Some((name, lacks(code)?)));
    let missing: Option<Vec<_>> = missing.collect();
    json!({
        "installed": path.as_ref().is_some_and(|p| p.is_file()),
        // a terminal that is isolated, or in another computer, has other fonts
        "scope": "system",
        "path": path,
        "braille": braille().filter(|_| LINUX),
        "missing_symbols": missing.map(|m| {
            m.into_iter().filter(|s| s.1).map(|s| s.0).collect::<Vec<_>>()
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_names_each_font_once_and_never_monospace() {
        let text = rule_text("C <D>\nA & B\nCharify Symbols\n\nA & B\n");
        assert!(text.contains(MARK));
        assert_eq!(text.matches("<match").count(), 2);
        assert!(text.contains("<string>A &amp; B</string></test>"));
        assert!(text.contains("<string>C &lt;D&gt;</string></test>"));
        assert!(!text.contains("<string>monospace"));
    }
}
