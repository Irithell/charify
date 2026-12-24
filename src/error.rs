//! Errors and warnings, each with a stable code for programs and a message for people.

use serde::Serialize;
use std::fmt;

/// Result whose error is an [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

/// Identifies the kind of an [`Error`]. The text form never changes between versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// An option or environment variable has an invalid value.
    InvalidConfig,
    /// Two valid options do not work together.
    Incompatible,
    /// The method cannot do what was asked, such as text from a mosaic method.
    UnsupportedFeature,
    /// This build has no neural networks, and the file of the one needed is missing or wrong.
    NetworkMissing,
    /// The command, flag, operation, or JSON is unknown or malformed.
    InvalidRequest,
    /// The input is missing, empty, unreadable, or larger than the byte limit.
    InvalidInput,
    /// The file is not PNG, JPEG, WebP, BMP, or GIF.
    UnsupportedFormat,
    /// The file is damaged or incomplete.
    DecodeFailed,
    /// The image has more pixels, or the drawing more rows, than allowed.
    TooLarge,
    /// The result could not be written.
    OutputFailed,
    /// The work took longer than the time limit.
    ProcessTimeout,
    /// The worker is closing.
    ShuttingDown,
}

impl Code {
    /// Returns the text form, such as `ERR_INVALID_INPUT`.
    pub fn as_str(self) -> &'static str {
        match self {
            Code::InvalidConfig => "ERR_INVALID_CONFIG",
            Code::Incompatible => "ERR_INCOMPATIBLE",
            Code::UnsupportedFeature => "ERR_UNSUPPORTED_FEATURE",
            Code::NetworkMissing => "ERR_NETWORK_MISSING",
            Code::InvalidRequest => "ERR_INVALID_REQUEST",
            Code::InvalidInput => "ERR_INVALID_INPUT",
            Code::UnsupportedFormat => "ERR_UNSUPPORTED_FORMAT",
            Code::DecodeFailed => "ERR_DECODE_FAILED",
            Code::TooLarge => "ERR_TOO_LARGE",
            Code::OutputFailed => "ERR_OUTPUT_FAILED",
            Code::ProcessTimeout => "ERR_PROCESS_TIMEOUT",
            Code::ShuttingDown => "ERR_SHUTTING_DOWN",
        }
    }
}

/// Describes why something failed. It is displayed as `CODE: message`.
#[derive(Clone, Debug)]
pub struct Error {
    /// Kind of failure.
    pub code: Code,
    /// Details, without the code.
    pub message: String,
}

impl Error {
    /// Creates an error.
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for Error {}

/// Reports something suspicious that did not stop the conversion.
#[derive(Clone, Debug, Serialize)]
pub struct Warning {
    /// Stable code, such as `WARN_FLAT_IMAGE`.
    pub code: &'static str,
    /// Details for people.
    pub message: String,
}

impl Warning {
    /// Creates a warning.
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
