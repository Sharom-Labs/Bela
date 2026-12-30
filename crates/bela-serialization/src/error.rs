//! Why something can't be stored, or a file can't be read.

use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The value has a class, or a detail, that files can't hold (Python's
    /// `TypeError`).
    Unsupported(String),
    /// The value goes beyond a limit of the format.
    Limit(String),
    /// The bytes are not a Bela file.
    NotAFile,
    /// The file has another version of the format, or other content.
    Version(u32),
    /// The file stops in the middle.
    EndsEarly,
    /// The checksum is right or not reached, but the content breaks a rule.
    Damaged(String),
    /// The file uses something that this release doesn't know.
    TooNew { needs: [u64; 3], what: String },
}

impl Error {
    pub(crate) fn damaged(why: impl Into<String>) -> Self {
        Error::Damaged(why.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported(what) | Error::Limit(what) => f.write_str(what),
            Error::NotAFile => f.write_str("not a Bela file"),
            Error::Version(version) => write!(
                f,
                "this file is of version {version} of the format, or holds something else than \
                 values; this is Bela {}, which reads version 1",
                env!("CARGO_PKG_VERSION")
            ),
            Error::EndsEarly => f.write_str("the file ends early"),
            Error::Damaged(why) => write!(f, "the file is damaged: {why}"),
            Error::TooNew {
                needs: [a, b, c],
                what,
            } => write!(
                f,
                "this file needs Bela {a}.{b}.{c} or newer (it uses {what}); this is Bela {}",
                env!("CARGO_PKG_VERSION")
            ),
        }
    }
}

impl std::error::Error for Error {}
