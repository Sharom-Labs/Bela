//! The errors of the holonomic algorithms, each naming the Python
//! exception SymPy raises at the same point.

use std::any::Any;

use bela_core::Expr;
use bela_polys::domain::PolyError;

#[derive(Debug)]
pub enum Error {
    /// An error of the core engine.
    Core(bela_core::Error),
    /// An exception of `sympy.polys.polyerrors`.
    Poly(PolyError),
    /// `TypeError(message)`.
    Type(String),
    /// `ZeroDivisionError(message)`.
    ZeroDivision(String),
    /// `AttributeError(message)`.
    Attribute(String),
    /// `NotImplementedError(message)`.
    NotImplemented(String),
    /// `NotHolonomicError(message)`.
    NotHolonomic(String),
    /// `PolynomialError("invalid polynomial representation: {e}")`, with
    /// `e` printed by the caller's `str`.
    InvalidPolyRep(Expr),
    /// Preserve the function/point payload for adapter-specific exception views.
    NotHyperSeries(Box<crate::Hf>, Expr),
    Singularity(Box<crate::Hf>, Expr),
    /// An operation that needs a host when none is installed.
    Unsupported(String),
    /// An error raised by the host, passed through unchanged.
    Host(Box<dyn Any + Send + Sync>),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<bela_core::Error> for Error {
    fn from(e: bela_core::Error) -> Error {
        Error::Core(e)
    }
}

impl From<PolyError> for Error {
    fn from(e: PolyError) -> Error {
        Error::Poly(e)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Core(e) => write!(f, "{e}"),
            Error::Poly(e) => write!(f, "{e:?}"),
            Error::Type(m) => write!(f, "TypeError: {m}"),
            Error::ZeroDivision(m) => write!(f, "ZeroDivisionError: {m}"),
            Error::Attribute(m) => write!(f, "AttributeError: {m}"),
            Error::NotImplemented(m) => write!(f, "NotImplementedError: {m}"),
            Error::NotHolonomic(m) => write!(f, "NotHolonomicError: {m}"),
            Error::InvalidPolyRep(e) => write!(
                f,
                "PolynomialError: invalid polynomial representation: {}",
                bela_core::display::to_str(e)
            ),
            Error::NotHyperSeries(_, x) => write!(f, "not a hypergeometric series about {x}"),
            Error::Singularity(_, x) => write!(f, "singularity at {x}"),
            Error::Unsupported(m) => write!(f, "unsupported: {m}"),
            Error::Host(_) => write!(f, "host error"),
        }
    }
}

impl std::error::Error for Error {}
