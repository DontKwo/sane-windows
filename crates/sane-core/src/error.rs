//! Domain and system errors for `sane-core`.

use std::fmt;
use std::io;

/// Errors returned by configuration, backend, snapshot, or cleanup operations.
#[derive(Debug)]
pub enum SaneError {
    Io(io::Error),
    Yaml(String),
    Json(String),
    Validation(String),
    PermissionDenied(String),
    CommandFailed(String),
    NotFound(String),
}

impl fmt::Display for SaneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::Yaml(msg) => write!(f, "YAML error: {msg}"),
            Self::Json(msg) => write!(f, "JSON error: {msg}"),
            Self::Validation(msg) => write!(f, "Validation error: {msg}"),
            Self::PermissionDenied(msg) => write!(f, "Administrator privileges required: {msg}"),
            Self::CommandFailed(msg) => write!(f, "Command failed: {msg}"),
            Self::NotFound(msg) => write!(f, "Not found: {msg}"),
        }
    }
}

impl std::error::Error for SaneError {}

impl From<io::Error> for SaneError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}
