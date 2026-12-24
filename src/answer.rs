//! The JSON that every command and the worker write: `ok` with `data` or `error`.

use crate::{
    config::Full,
    convert::Saved,
    info::{Detail, Listed},
};
use charify::{Code, Data, Error, Result, Warning};
use serde::{Serialize, Serializer, ser::SerializeStruct};
use serde_json::Value;
use std::io::{ErrorKind, Write, stdout};

/// One response. Fields without a value are left out.
#[derive(Serialize)]
pub struct Answer {
    /// Copied from the worker request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    ok: bool,
    /// Path of the image, in a batch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Reply>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    warnings: Vec<Warning>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Failure>,
}

/// Content of `data`. All but the plain one keep the order of their fields.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Reply {
    Drawing(Box<Data>),
    File(Saved),
    Config(Box<Full>),
    Methods(Vec<Listed>),
    Method(Box<Detail>),
    Plain(Value),
}

struct Failure(Error);

impl Serialize for Failure {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut out = s.serialize_struct("Error", 2)?;
        out.serialize_field("code", self.0.code.as_str())?;
        out.serialize_field("message", &self.0.to_string())?;
        out.end()
    }
}

impl Answer {
    pub fn new(result: Result<(Reply, Vec<Warning>)>) -> Self {
        let (data, warnings, error) = match result {
            Ok((data, warnings)) => (Some(data), warnings, None),
            Err(e) => (None, Vec::new(), Some(Failure(e))),
        };
        Self {
            id: None,
            ok: error.is_none(),
            file: None,
            data,
            warnings,
            error,
        }
    }

    pub fn is_ok(&self) -> bool {
        self.ok
    }

    /// Writes the response to stdout, in one line unless `pretty`.
    pub fn write(&self, pretty: bool) -> std::io::Result<()> {
        let mut line = match pretty {
            true => serde_json::to_vec_pretty(self)?,
            false => serde_json::to_vec(self)?,
        };
        line.push(b'\n');
        let mut out = stdout().lock();
        out.write_all(&line)?;
        out.flush()
    }
}

/// Writes plain text to stdout. A reader that closes early, as in `| head`, is not an error.
pub fn print(text: &str) -> Result<()> {
    write_text(text).map(|_| ())
}

/// The same, and returns whether someone is still reading.
pub fn write_text(text: &str) -> Result<bool> {
    let mut out = stdout().lock();
    let end = if text.ends_with('\n') { "" } else { "\n" };
    match write!(out, "{text}{end}").and_then(|()| out.flush()) {
        Err(e) if e.kind() != ErrorKind::BrokenPipe => Err(Error::new(
            Code::OutputFailed,
            format!("could not write to stdout: {e}"),
        )),
        result => Ok(result.is_ok()),
    }
}
