//! Orders and ideals of number fields (`sympy/polys/numberfields/`
//! `modules.py`, `basis.py`, `primes.py`, `utilities.py`): modules over
//! `ZZ` in a number field, the maximal order by the Round Two algorithm
//! and the decomposition of rational primes.

pub mod basis;
pub mod homs;
pub mod modules;
pub mod primes;
pub mod utilities;

use std::fmt;

use crate::domain::PolyError;
use crate::matrices::DMError;

/// The errors of the number field modules.
#[derive(Clone, Debug)]
pub enum NFError {
    /// `ClosureFailure`.
    Closure(String),
    /// `StructureError`.
    Structure(String),
    /// `MissingUnityError`.
    MissingUnity(String),
    /// `UnificationFailed`.
    Unification(String),
    /// `ValueError`.
    Value(String),
    /// `NotImplementedError`.
    NotImplemented(String),
    /// `DMRankError`.
    Rank(String),
    Matrix(DMError),
    Poly(PolyError),
}

impl fmt::Display for NFError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NFError::Closure(m)
            | NFError::Structure(m)
            | NFError::MissingUnity(m)
            | NFError::Unification(m)
            | NFError::Value(m)
            | NFError::NotImplemented(m)
            | NFError::Rank(m) => write!(f, "{m}"),
            NFError::Matrix(e) => write!(f, "{e}"),
            NFError::Poly(e) => write!(f, "{e}"),
        }
    }
}

impl From<DMError> for NFError {
    fn from(e: DMError) -> NFError {
        NFError::Matrix(e)
    }
}

impl From<PolyError> for NFError {
    fn from(e: PolyError) -> NFError {
        NFError::Poly(e)
    }
}

pub type NFResult<T> = Result<T, NFError>;
