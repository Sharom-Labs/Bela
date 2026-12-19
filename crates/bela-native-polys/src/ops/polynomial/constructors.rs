//! The named constructors `Polynomial.interpolate(points, x)` (the
//! polynomial of lowest degree through the points) and
//! `Polynomial.cyclotomic(n, x)`.
use std::sync::Arc;

use num_traits::ToPrimitive;
use bela_core::traverse::has;
use bela_core::{Error, Expr, Node};
use bela_polytools::prelude::*;

use super::ring::Floor;
use super::view;
use crate::context::readers;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Items, Result, Value};
use bela_assumptions_checked::native_holes as holes;

/// A variable argument: a symbol.
fn variable(c: &Ctx<'_>, value: &Value, what: &str) -> Result<Expr> {
    let x = c.convert(value)?;
    if !matches!(x.node(), Node::Symbol(_)) {
        return Err(Error::Type(format!(
            "{what} needs a symbol for the variable, not {}",
            bela_core::display::to_str(&x)
        ))
        .into());
    }
    Ok(x)
}

fn in_variable(c: &Ctx<'_>, expression: Expr, x: Expr) -> Result<Value> {
    view::make(c.core, expression, Arc::from([x]), Floor::Integers)
}

/// The interpolant with the hole "the x-values differ" on each coefficient
/// (a one-branch `Piecewise`, the native way to record where a result is
/// valid), for the pairs of x-values not known to differ. Cancellation can
/// remove every denominator x_i - x_j, so the hole is not otherwise visible.
fn with_hole(c: &Ctx<'_>, e: Expr, xs: &[Expr], x: &Expr) -> Result<Expr> {
    let mut poles = Vec::new();
    for (i, u) in xs.iter().enumerate() {
        for v in &xs[i + 1..] {
            let d = c.core.sub(u, v)?;
            if d.as_number().is_none() {
                poles.push(d);
            }
        }
    }
    if poles.is_empty() {
        return Ok(e);
    }
    let poly = c.core.poly_new(&e, std::slice::from_ref(x), None)?;
    let mut terms = Vec::new();
    for (exponents, k) in c.core.poly_terms(&poly) {
        let k = holes::exclude_poles(c.core, k, poles.clone(), None)?;
        terms.push(
            c.core
                .mul([k, c.core.pow(x, &c.core.integer(exponents[0] as i64))?])?,
        );
    }
    Ok(c.core.add(terms)?)
}

fn point_value(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    view::expression_of(c, v)?.map_or_else(|| c.convert(v), Ok)
}

/// The `(x, y)` pairs of a dict or of a list of pairs.
fn pairs(c: &Ctx<'_>, points: &Value) -> Result<Vec<(Expr, Expr)>> {
    let raw: Vec<(Value, Value)> = match c.items(points)? {
        Some(Items::Mapping(items)) => items,
        Some(Items::Sequence(items)) => items
            .iter()
            .map(|item| match readers::unpack(c, item, 2)?.as_slice() {
                [a, b] => Ok((a.clone(), b.clone())),
                _ => unreachable!("unpacked two items"),
            })
            .collect::<Result<_>>()?,
        _ => {
            return Err(Error::Type(
                "interpolate needs a list of (x, y) pairs or a dict {x: y}".into(),
            )
            .into());
        }
    };
    raw.iter()
        .map(|(a, b)| Ok((point_value(c, a)?, point_value(c, b)?)))
        .collect()
}

/// Whether `a - b` expands to zero.
fn same(c: &Ctx<'_>, a: &Expr, b: &Expr) -> Result<bool> {
    Ok(c.core.expand(&c.core.sub(a, b)?)?.is_zero())
}

pub static INTERPOLATE: Op = Op::method(
    "Polynomial.interpolate",
    "sympy_bela.Polynomial.interpolate",
    "Polynomial",
    &[pos("points", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        let x = variable(c, &a.value(1), "interpolate")?;
        let mut xs: Vec<Expr> = vec![];
        let mut ys: Vec<Expr> = vec![];
        for (u, v) in pairs(c, &a.value(0))? {
            if has(&u, &x) || has(&v, &x) {
                return Err(Error::InvalidArgument(format!(
                    "the points must not involve the variable {}",
                    bela_core::display::to_str(&x)
                ))
                .into());
            }
            let mut seen = None;
            for (i, w) in xs.iter().enumerate() {
                if same(c, w, &u)? {
                    seen = Some(i);
                    break;
                }
            }
            match seen {
                Some(i) if same(c, &ys[i], &v)? => {}
                Some(i) => {
                    let shown = bela_core::display::to_str;
                    return Err(Error::InvalidArgument(format!(
                        "two values at {} = {}: {} and {}",
                        shown(&x),
                        shown(&u),
                        shown(&ys[i]),
                        shown(&v)
                    ))
                    .into());
                }
                None => {
                    xs.push(u);
                    ys.push(v);
                }
            }
        }
        if xs.is_empty() {
            return Err(
                Error::InvalidArgument("interpolate needs at least one point".into()).into(),
            );
        }
        let e = c.core.expand(&c.core.interpolate(Some(&xs), &ys, &x)?)?;
        let e = with_hole(c, e, &xs, &x)?;
        in_variable(c, e, x)
    },
)
.staticmethod();

pub static CYCLOTOMIC: Op = Op::method(
    "Polynomial.cyclotomic",
    "sympy_bela.Polynomial.cyclotomic",
    "Polynomial",
    &[pos("n", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        let n = readers::integer(c, &a.value(0))?;
        let n = n.to_u64().filter(|n| *n > 0).ok_or_else(|| {
            Error::InvalidArgument(format!(
                "the cyclotomic polynomial needs a positive integer order, not {n}"
            ))
        })?;
        let x = variable(c, &a.value(1), "cyclotomic")?;
        in_variable(c, c.core.cyclotomic_poly_expr(n, &x)?, x)
    },
)
.staticmethod();
