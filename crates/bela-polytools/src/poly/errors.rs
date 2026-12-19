//! Errors of the polynomial algorithms as bela errors, with SymPy's
//! exception types (`sympy.polys.polyerrors`).
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::domain::PolyError;

use crate::error::Error;
use crate::expr::Expr;

/// SymPy's `PolificationFailed`: the expression has no generators.
pub struct PolificationFailed {
    pub(crate) expr: Expr,
}

pub fn poly_err(e: PolyError) -> Error {
    match e {
        PolyError::Memory => Error::Memory,
        PolyError::ShiftOverflow => Error::ShiftOverflow,
        PolyError::Overflow(m) => Error::Overflow(m),
        PolyError::Type(m) => Error::Type(m),
        PolyError::Value(m) => Error::InvalidArgument(m),
        PolyError::NotImplemented(m) => Error::NotImplemented(m),
        PolyError::Domain(m) => Error::Polynomial(format!("DomainError: {m}")),
        PolyError::ExactQuotientFailed => {
            Error::Polynomial("ExactQuotientFailed: exact quotient failed".into())
        }
        PolyError::NotInvertible => Error::Polynomial("NotInvertible: zero divisor".into()),
        PolyError::NotReversible => Error::Polynomial("NotReversible: not reversible".into()),
        PolyError::PolynomialDivisionFailed => {
            Error::Polynomial("PolynomialDivisionFailed: polynomial division failed".into())
        }
        PolyError::HeuristicGCDFailed => Error::Polynomial("HeuristicGCDFailed: no luck".into()),
        PolyError::EvaluationFailed => Error::Polynomial("EvaluationFailed: no luck".into()),
        PolyError::ExtraneousFactors => {
            Error::Polynomial("ExtraneousFactors: extraneous factors".into())
        }
        // `densearith`'s and `rings`' `ZeroDivisionError("polynomial division")`.
        PolyError::ZeroDivision => Error::ZeroDivision("polynomial division".into()),
        // `CoercionFailed`: a coefficient isn't in the domain.
        PolyError::Other(m)
            if m.starts_with("CoercionFailed: ") || m.starts_with("GeneratorsError: ") =>
        {
            Error::Polynomial(m)
        }
        PolyError::Other(m) if m.starts_with("can't convert ") => {
            Error::Polynomial(format!("CoercionFailed: {m}"))
        }
        e => Error::Unsupported(format!("polynomial algorithm failed: {e}")),
    }
}

/// Whether an `Error::Polynomial` message is SymPy's `PolynomialError`
/// (or a subclass), rather than another `BasePolynomialError`.
pub fn is_polynomial_error(m: &str) -> bool {
    match m.split_once(": ") {
        Some((k, _)) if k.chars().all(|c| c.is_ascii_alphabetic()) => {
            k == "MultivariatePolynomialError" || k == "PolificationFailed"
        }
        _ => true,
    }
}

#[cfg(test)]
#[path = "errors/tests.rs"]
mod tests;
