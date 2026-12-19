//! `CompanionMatrix(poly)` (`sympy/matrices/expressions/companion.py`):
//! the companion matrix of a monic univariate `Poly` of degree at least 1.
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyBasicContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{MatClass, raw};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

fn invalid(p: &Expr, why: &str) -> Error {
    Error::InvalidArgument(format!("{} must be {why}.", bela_core::display::to_str(p)))
}

/// `CompanionMatrix(poly)`.
pub fn new(ctx: &Context, p: &Expr) -> Result<Expr> {
    if !crate::is_poly_node(p) {
        return Err(invalid(p, "a Poly instance"));
    }
    let f = ctx.poly_of_node(p)?;
    if !ctx.poly_lc(&f).is_one() {
        return Err(invalid(p, "a monic polynomial"));
    }
    if f.gens.len() != 1 {
        return Err(invalid(p, "a univariate polynomial"));
    }
    if ctx.poly_degree(&f, 0).is_none_or(|d| d < 1) {
        return Err(Error::InvalidArgument(format!(
            "{} must have degree not less than 1.",
            bela_core::display::to_str(p)
        )));
    }
    Ok(raw(ctx, MatClass::CompanionMatrix, vec![p.clone()]))
}

/// The size: the degree of the poly.
pub fn size(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let f = ctx.poly_of_node(&e.args()[0])?;
    Ok(ctx.int(ctx.poly_degree(&f, 0).unwrap_or(0)))
}

/// `_entry(i, j)`: the negated coefficients in the last column, ones on
/// the subdiagonal.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let f = ctx.poly_of_node(&e.args()[0])?;
    let n = ctx.poly_degree(&f, 0).unwrap_or(0);
    let (Some(i), Some(j)) = (super::as_int(i), super::as_int(j)) else {
        return Err(Error::Type("list indices must be integers".into()));
    };
    if j == n - 1 {
        let coeffs = ctx.poly_all_coeffs(&f)?;
        let k = coeffs.len() as i64 - 1 - i;
        let c = usize::try_from(k)
            .ok()
            .and_then(|k| coeffs.get(k))
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        return Ok(ctx.neg_(c));
    }
    Ok(if i == j + 1 { ctx.one() } else { ctx.zero() })
}
