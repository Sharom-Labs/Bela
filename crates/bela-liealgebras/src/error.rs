//! The errors SymPy's `liealgebras` raises, by Python exception class.

use std::fmt;

/// An error as SymPy raises it: the Python exception class and message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// `ValueError`: an invalid rank or simple root.
    Value(String),
    /// `IndexError`: a list or matrix index out of range.
    Index(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn value(msg: &str) -> Self {
        Error::Value(msg.to_string())
    }

    /// Python's error for `root[i] = v` out of range.
    pub(crate) fn list_assignment() -> Self {
        Error::Index("list assignment index out of range".to_string())
    }

    /// SymPy's error for `m[i, j]` with `i` (or `j`) out of range.
    pub(crate) fn matrix_index(i: i64) -> Self {
        Error::Index(format!("Index out of range: a[{i}]"))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Value(m) => write!(f, "ValueError: {m}"),
            Error::Index(m) => write!(f, "IndexError: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// Python's index normalization: `i` in `-len..len`, counted from the end
/// when negative; `None` when out of range.
pub(crate) fn py_index(i: i64, len: usize) -> Option<usize> {
    let len = len as i64;
    let j = if i < 0 { i + len } else { i };
    (0..len).contains(&j).then_some(j as usize)
}
