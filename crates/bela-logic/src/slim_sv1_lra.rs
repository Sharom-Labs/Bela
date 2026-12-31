//! Rational-expression transport for the LRA tableau pivot.
use crate::lra::BigRational;
use bela_core::{Context, Error, Expr, Result};

pub fn rational(entry: &Expr) -> Result<BigRational> {
    entry
        .as_number()
        .filter(|n| n.as_fraction().is_some())
        .and_then(|n| n.exact_value())
        .ok_or_else(|| Error::Type("a rational matrix".into()))
}

pub fn pivot(c: &Context, rows: &[Vec<BigRational>], i: usize, j: usize) -> Result<Vec<Vec<Expr>>> {
    crate::lra::pivot(rows, i, j)
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|entry| c.rational(entry.numer().clone(), entry.denom().clone()))
                .collect()
        })
        .collect()
}
