//! `RootSum(poly, Lambda(var, expr), quadratic=quadratic)` for the Risch
//! code (see [`bela_polytools::rootsum`]).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::RootsumContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use bela_polytools::poly::Poly;

/// `RootSum(poly, Lambda(var, expr), quadratic=quadratic)`.
pub fn root_sum(
    c: &Context,
    poly: &Poly,
    var: &Expr,
    expr: &Expr,
    quadratic: bool,
) -> Result<Expr> {
    if poly.gens.len() != 1 {
        return Err(Error::Polynomial(
            "MultivariatePolynomialError: only univariate polynomials are allowed".into(),
        ));
    }
    let lambda = c.lambda1(var, expr)?;
    let pe = c.poly_as_expr(poly);
    c.rootsum_new(
        &pe,
        Some(&lambda),
        Some(&poly.gens[0]),
        true,
        quadratic,
        false,
    )
}
