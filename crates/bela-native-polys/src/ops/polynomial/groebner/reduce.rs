//! Division by the basis: `G.reduce(p)` is `(quotients, remainder)` with
//! p = Σ qᵢ·gᵢ + r, `G.remainder(p)` the remainder alone (the normal form)
//! and `G.contains(p)` whether p lies in the ideal (the remainder is zero).
//! Division is over the field of fractions of the coefficient ring. Also
//! the attributes `G.variables` and `G.monomial_order`.
use bela_core::{Error, Expr};
use bela_polytools::groebner::GroebnerContext;
use bela_polytools::prelude::*;

use super::super::arithmetic::operand;
use super::super::ring::Floor;
use super::super::view::{not_polynomial, obstacle};
use super::basis::common_polys;
use super::{order, receiver};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

/// The quotients and remainder of argument 1 by the receiver's basis, with
/// the floor of the results.
fn divide(c: &Ctx<'_>, a: &Args) -> Result<(Vec<Expr>, Expr, Floor)> {
    let b = receiver(a)?;
    let p = operand(c, &a.value(1))?
        .ok_or_else(|| Error::Type("a Gröbner basis reduces polynomials".into()))?;
    if let Some(why) = obstacle(&p.expression, &b.variables) {
        return Err(not_polynomial(c, &p.expression, &b.variables, &why));
    }
    let floor = p.view.map_or(b.floor, |(_, f)| b.floor.join(f));
    if b.polynomials.is_empty() {
        return Ok((vec![], c.core.expand(&p.expression)?, floor));
    }
    let mut exprs = Vec::with_capacity(b.polynomials.len() + 1);
    exprs.push(p.expression);
    exprs.extend(b.polynomials.iter().cloned());
    let polys = common_polys(c, &exprs, &b.variables)?;
    let (q, r) = c
        .core
        .groebner_divide(&polys[0], &polys[1..], b.basis.order, true)
        .map_err(Error::from)?;
    // Quotients over the field widen the ring as division does.
    let floor = match r.dom {
        bela_polys::domain::Dom::ZZ => floor,
        _ => floor.join(Floor::Rationals),
    };
    let q = q.iter().map(|q| c.core.poly_as_expr(q)).collect();
    Ok((q, c.core.poly_as_expr(&r), floor))
}

fn view(c: &Ctx<'_>, a: &Args, e: Expr, floor: Floor) -> Result<Value> {
    let b = receiver(a)?;
    super::super::view::make(c.core, e, b.variables.clone(), floor)
}

pub static REDUCE: Op = Op::method(
    "NativeGroebnerBasis.reduce",
    "sympy_bela._sympy_bela.GroebnerBasis.reduce",
    "NativeGroebnerBasis",
    &[pos("self", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    |c, a| {
        let (q, r, floor) = divide(c, a)?;
        let quotients = q
            .into_iter()
            .map(|q| view(c, a, q, floor))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Tuple(vec![
            Value::List(quotients),
            view(c, a, r, floor)?,
        ]))
    },
);

pub static REMAINDER: Op = Op::method(
    "NativeGroebnerBasis.remainder",
    "sympy_bela._sympy_bela.GroebnerBasis.remainder",
    "NativeGroebnerBasis",
    &[pos("self", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    |c, a| {
        let (_, r, floor) = divide(c, a)?;
        view(c, a, r, floor)
    },
);

pub static CONTAINS: Op = Op::method(
    "NativeGroebnerBasis.contains",
    "sympy_bela._sympy_bela.GroebnerBasis.contains",
    "NativeGroebnerBasis",
    &[pos("self", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    |c, a| Ok(Value::Bool(divide(c, a)?.1.is_zero())),
);

pub static VARIABLES: Op = Op::method(
    "NativeGroebnerBasis.variables",
    "sympy_bela._sympy_bela.GroebnerBasis.variables",
    "NativeGroebnerBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |_, a| {
        let b = receiver(a)?;
        Ok(Value::Tuple(
            b.variables.iter().cloned().map(Value::Expr).collect(),
        ))
    },
);

pub static MONOMIAL_ORDER: Op = Op::method(
    "NativeGroebnerBasis.monomial_order",
    "sympy_bela._sympy_bela.GroebnerBasis.monomial_order",
    "NativeGroebnerBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |_, a| Ok(Value::str(order::canonical(receiver(a)?.basis.order))),
);
