//! Error type for the old-blocks adapter.

use std::fmt;
use std::io;

/// Adapter error classes.
#[derive(Debug)]
pub enum Error {
    /// Filesystem failure (snapshot copy, output writing).
    Io(io::Error),
    /// The stored bytes violate the old key-layout invariants (bad cursor,
    /// bad height-index entry, index pointing at a missing body).
    Corrupt(String),
    /// LevelDB open/read failure.
    Db(String),
}

impl Error {
    pub fn corrupt(msg: impl Into<String>) -> Self {
        Error::Corrupt(msg.into())
    }

    pub fn db(msg: impl Into<String>) -> Self {
        Error::Db(msg.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io error: {}", e),
            Error::Corrupt(msg) => write!(f, "corrupt old block store: {}", msg),
            Error::Db(msg) => write!(f, "leveldb error: {}", msg),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
