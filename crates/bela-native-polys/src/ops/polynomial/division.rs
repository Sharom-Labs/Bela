//! `divmod(P, Q)`, `P // Q` and `P % Q`: P = Q·q + r with deg r < deg Q.
//!
//! Division is over the field of fractions of the coefficient ring, so ℤ
//! widens to ℚ where the quotient needs it. Several variables have no
//! remainder that is independent of a monomial order, so only exact
//! division is defined there.
use std::sync::Arc;

use bela_core::{Error, Expr};
use bela_polytools::prelude::*;

use super::arithmetic::{common, operand};
use super::ring::Floor;
use super::view::{self, Polynomial};
use crate::op::{Op, Ty, pos};
use crate::payload::OperandSide;
use crate::{Ctx, Result, Value};

fn view_of(e: Expr, variables: &Arc<[Expr]>, floor: Floor) -> Value {
    // poly_as_expr is already in expanded canonical form.
    Polynomial {
        expression: e,
        variables: variables.clone(),
        floor,
    }
    .value()
}

/// Quotient and remainder of `f` by `g` as views in `variables`.
pub(super) fn divide(
    c: &Ctx<'_>,
    f: &Expr,
    g: &Expr,
    variables: &Arc<[Expr]>,
    floor: Floor,
) -> Result<(Value, Value)> {
    let cx = c.core;
    let polys = cx
        .parallel_polys(&[f.clone(), g.clone()], variables)?
        .ok_or_else(|| Error::InvalidArgument("division needs polynomial operands".into()))?;
    let (pf, pg) = (&polys[0], &polys[1]);
    if cx.poly_is_zero(pg) {
        return Err(Error::ZeroDivision("polynomial division by zero".into()).into());
    }
    let (q, r) = cx.poly_div(pf, pg)?;
    if variables.len() > 1 && !cx.poly_is_zero(&r) {
        let shown = |e: &Expr| bela_core::display::to_str(e);
        let names = variables.iter().map(shown).collect::<Vec<_>>().join(", ");
        return Err(Error::InvalidArgument(format!(
            "{} does not divide {} exactly, and division with remainder in several \
             variables depends on a monomial order; use \
             groebner_basis([divisor], {names}, monomial_order=...).reduce(dividend)",
            shown(g),
            shown(f)
        ))
        .into());
    }
    Ok((
        view_of(cx.poly_as_expr(&q), variables, floor),
        view_of(cx.poly_as_expr(&r), variables, floor),
    ))
}

pub static DIVMOD: Op = Op::method(
    "Polynomial.__divmod__",
    "sympy_bela.Polynomial.__divmod__",
    "Polynomial",
    &[pos("self", Ty::Any), pos("divisor", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = view::this(a)?;
        let divisor = operand(c, &a.value(1))?
            .ok_or_else(|| Error::Type("a polynomial divides only by a polynomial".into()))?;
        let (variables, floor) = common(this, &divisor, OperandSide::Left).ok_or_else(|| {
            Error::InvalidArgument(format!(
                "{} is not a polynomial in this polynomial's variables",
                bela_core::display::to_str(&divisor.expression)
            ))
        })?;
        let (q, r) = divide(c, &this.expression, &divisor.expression, &variables, floor)?;
        Ok(Value::Tuple(vec![q, r]))
    },
);
