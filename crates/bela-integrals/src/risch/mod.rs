//! The Risch algorithm for transcendental elementary functions
//! (`sympy/integrals/risch.py`).
//!
//! - [`extension`]: `DifferentialExtension`, the monomial tower;
//! - [`poly`]: the `Poly` idioms the algorithm is written with;
//! - [`basics`]: `integer_powers`, `gcdex_diophantine`, `frac_in`,
//!   `as_poly_1t`, `derivation`;
//! - [`split`]: splitting factorizations and the canonical representation;
//! - [`hermite`]: Hermite reduction and polynomial reduction;
//! - [`laurent`]: `laurent_series`, `recognize_derivative`,
//!   `recognize_log_derivative`;
//! - [`residue`]: the Lazard-Rioboo-Rothstein-Trager resultant reduction;
//! - [`primitive`], [`hyperexponential`], [`hypertangent`]: the
//!   integration of each kind of monomial;
//! - [`nonelementary`] has `NonElementaryIntegral`;
//! - [`proof`]: proofs that there is no elementary integral, for more integrands;
//! - [`check`]: a quick check of the answers;
//! - [`constants`]: constants of the integrand as parameters;
//! - [`integrate`] has `risch_integrate`.
//!
//! The Risch differential equation is in [`super::rde`], the parametric
//! problems in [`super::prde`].
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod basics;
pub(crate) mod check;
pub(crate) mod claims;
mod constants;
pub mod extension;
pub mod hermite;
pub mod hyperexponential;
pub mod hypertangent;
pub mod integrate;
pub mod laurent;
mod logpow;
pub mod nonelementary;
pub mod poly;
pub mod primitive;
pub(crate) mod proof;
pub mod residue;
pub mod rootsum;
pub mod split;

pub use extension::{Case, DiffExt, Given, TFunc};

use crate::error::Error;

/// An error of the Risch code: SymPy's `NonElementaryIntegralException`
/// (the integral, or the differential equation, has no elementary
/// solution in the field) or any other error.
#[derive(Clone, Debug, PartialEq)]
pub enum RischError {
    NonElementary,
    Err(Error),
}

impl From<Error> for RischError {
    fn from(e: Error) -> Self {
        RischError::Err(e)
    }
}

pub type RResult<T> = std::result::Result<T, RischError>;

/// SymPy's `NotImplementedError(msg)`.
pub(crate) fn not_impl(m: impl Into<String>) -> RischError {
    RischError::Err(Error::NotImplemented(m.into()))
}

/// SymPy's `ValueError(msg)`.
pub(crate) fn value_error(m: impl Into<String>) -> RischError {
    RischError::Err(Error::InvalidArgument(m.into()))
}

#[cfg(test)]
mod tests;
