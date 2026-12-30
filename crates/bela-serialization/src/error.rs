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
    /// A file of the same family that holds something else than values.
    Content,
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

fn own_release() -> [u64; 3] {
    let number = |text: &str| text.parse().unwrap_or(0);
    [
        number(env!("CARGO_PKG_VERSION_MAJOR")),
        number(env!("CARGO_PKG_VERSION_MINOR")),
        number(env!("CARGO_PKG_VERSION_PATCH")),
    ]
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported(what) | Error::Limit(what) => f.write_str(what),
            Error::NotAFile => f.write_str("not a Bela file"),
            Error::Content => f.write_str("a Bela file that does not hold values"),
            Error::EndsEarly => f.write_str("the file ends early"),
            Error::Damaged(why) => write!(f, "the file is damaged: {why}"),
            // A file can name a release that lacks what it uses: a limit, or
            // a mistake of another program that wrote it.
            Error::TooNew { needs, what } if *needs <= own_release() => write!(
                f,
                "this file uses {what}, which this Bela {} cannot read",
                env!("CARGO_PKG_VERSION")
            ),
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
