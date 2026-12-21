//! Unified error type for lanbeam.
//!
//! Every fallible operation returns [`Result<T>`], so the rest of the crate
//! can propagate failures with `?` instead of panicking or calling `unwrap`.

use std::fmt;
use std::io;

/// Convenience alias used across the crate.
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// Any I/O failure (sockets, files, streams).
    Io(io::Error),
    /// QR code rendering failure.
    Qr(qrcode::types::QrError),
    /// A recoverable, human-readable error.
    Msg(String),
}

impl Error {
    /// Build a human-readable error without an underlying I/O cause.
    pub fn msg(message: impl Into<String>) -> Self {
        Error::Msg(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(err) => write!(f, "I/O error: {err}"),
            Error::Qr(err) => write!(f, "QR error: {err}"),
            Error::Msg(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(err) => Some(err),
            Error::Qr(err) => Some(err),
            Error::Msg(_) => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Error::Io(err)
    }
}

impl From<qrcode::types::QrError> for Error {
    fn from(err: qrcode::types::QrError) -> Self {
        Error::Qr(err)
    }
}
