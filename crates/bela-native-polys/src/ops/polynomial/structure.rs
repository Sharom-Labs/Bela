//! Coefficients, degrees, the leading and trailing parts, and `monic`.
//!
//! `coefficient`, `term` and `monomial` take one positional selector:
//! `"leading"`, `"trailing"` (the lowest nonzero term) or a monomial with
//! coefficient 1 in the variables. Terms of several variables are ordered by
//! `monomial_order=` (default lex in the listed variable order).
use std::cmp::Ordering;
use std::sync::Arc;

use bela_core::{Context, Error, Expr, Special};
use bela_polytools::prelude::*;

use super::groebner::order;
use super::ring::Floor;
use super::view::{self, Polynomial};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, posonly, varargs};
use crate::{Args, Ctx, Result, Value};

/// `x**a * y**b * ...` for the exponents of one term.
pub(super) fn monomial(c: &Context, variables: &[Expr], exponents: &[usize]) -> Result<Expr> {
    let mut factors = Vec::new();
    for (v, &e) in variables.iter().zip(exponents) {
        if e > 0 {
            factors.push(c.pow(v, &c.integer(e as i64))?);
        }
    }
    Ok(c.mul(factors)?)
}

/// The nonzero terms of `p`.
fn terms(c: &Ctx<'_>, p: &Polynomial) -> Result<Vec<(Vec<usize>, Expr)>> {
    let poly = p.poly(c.core)?;
    Ok(c.core
        .poly_terms(&poly)
        .into_iter()
        .filter(|(_, k)| !k.is_zero())
        .collect())
}

/// The largest sum of the exponents at `indices` over the terms; the zero
/// polynomial has degree -infinity.
fn degree_in(c: &Ctx<'_>, p: &Polynomial, indices: &[usize]) -> Result<Value> {
    let degree = terms(c, p)?
        .iter()
        .map(|(e, _)| indices.iter().map(|&i| e[i]).sum::<usize>())
        .max();
    Ok(degree.map_or_else(
        || Value::Expr(c.core.special(Special::NegativeInfinity)),
        |d| Value::int(d as i64),
    ))
}

pub static COEFFICIENTS: Op = super::method!(
    "Polynomial.coefficients",
    "sympy_bela.Polynomial.coefficients",
    |c, a| {
        let p = view::this(a)?;
        let mut out = Vec::new();
        for (exponents, k) in terms(c, p)? {
            let m = monomial(c.core, &p.variables, &exponents)?;
            out.push((Value::Expr(m), Value::Expr(k)));
        }
        Ok(Value::Dict(out))
    },
);

pub static COEFFICIENTS_BY_POWER: Op = Op::method(
    "Polynomial.coefficients_by_power",
    "sympy_bela.Polynomial.coefficients_by_power",
    "Polynomial",
    &[pos("self", Ty::Any), opt("x", Ty::Any, Lit::None)],
    Ty::Any,
    coefficients_by_power,
);

/// Index k holds the coefficient of xᵏ; with several variables the entries
/// are polynomials in the others.
fn coefficients_by_power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = view::this(a)?;
    let given = a.value(1);
    let i = if given.is_none() {
        if p.variables.len() != 1 {
            return Err(Error::InvalidArgument(
                "coefficients_by_power() of a polynomial in several variables needs the \
                 variable whose powers index the list, as in coefficients_by_power(x)"
                    .into(),
            )
            .into());
        }
        0
    } else {
        p.index_of(&c.convert(&given)?)?
    };
    let all = terms(c, p)?;
    let Some(top) = all.iter().map(|(e, _)| e[i]).max() else {
        return Ok(Value::List(vec![]));
    };
    let others: Arc<[Expr]> = p
        .variables
        .iter()
        .enumerate()
        .filter(|(j, _)| *j != i)
        .map(|(_, v)| v.clone())
        .collect();
    let mut parts: Vec<Vec<Expr>> = vec![vec![]; top + 1];
    for (e, k) in all {
        let rest: Vec<usize> = (0..e.len()).filter(|&j| j != i).map(|j| e[j]).collect();
        let m = monomial(c.core, &others, &rest)?;
        parts[e[i]].push(c.core.mul([k, m])?);
    }
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        let e = c.core.add(part)?;
        out.push(if others.is_empty() {
            Value::Expr(e)
        } else {
            view::make(c.core, e, others.clone(), p.floor)?
        });
    }
    Ok(Value::List(out))
}

pub static DEGREE: Op = Op::method(
    "Polynomial.degree",
    "sympy_bela.Polynomial.degree",
    "Polynomial",
    &[
        pos("self", Ty::Any),
        varargs("variables", Ty::Any),
        kwonly("total", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    degree,
);

fn degree(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = view::this(a)?;
    let total = a.truthy(c, 2)?;
    if total && !a.varargs.is_empty() {
        return Err(Error::InvalidArgument(
            "degree() takes either variables or total=True, not both".into(),
        )
        .into());
    }
    let indices: Vec<usize> = if total {
        (0..p.variables.len()).collect()
    } else if a.varargs.is_empty() {
        if p.variables.len() != 1 {
            return Err(Error::InvalidArgument(
                "degree() of a polynomial in several variables is ambiguous; use degree(x) \
                 for one variable, degree(x, y) for the joint degree or degree(total=True)"
                    .into(),
            )
            .into());
        }
        vec![0]
    } else {
        let mut out = Vec::with_capacity(a.varargs.len());
        for v in &a.varargs {
            let i = p.index_of(&c.convert(v)?)?;
            if out.contains(&i) {
                return Err(Error::InvalidArgument(format!(
                    "variable {} is listed twice",
                    bela_core::display::to_str(&p.variables[i])
                ))
                .into());
            }
            out.push(i);
        }
        out
    };
    degree_in(c, p, &indices)
}

pub static DEGREES: Op =
    super::method!("Polynomial.degrees", "sympy_bela.Polynomial.degrees", |c, a| {
        let p = view::this(a)?;
        let mut out = Vec::with_capacity(p.variables.len());
        for i in 0..p.variables.len() {
            out.push(degree_in(c, p, &[i])?);
        }
        Ok(Value::Tuple(out))
    },);

/// What a selector names: one end of the term order, or a monomial's
/// exponents.
enum Selector {
    Leading,
    Trailing,
    Monomial(Vec<usize>),
}

fn selector(c: &Ctx<'_>, p: &Polynomial, value: &Value) -> Result<Selector> {
    if let Some(text) = c.string_value(value) {
        return match &*text {
            "leading" => Ok(Selector::Leading),
            "trailing" => Ok(Selector::Trailing),
            _ => Err(Error::InvalidArgument(format!(
                "unknown selector '{text}'; pass \"leading\", \"trailing\" or a monomial"
            ))
            .into()),
        };
    }
    let m = view::expression_of(c, value)?.map_or_else(|| c.convert(value), Ok)?;
    let not_monomial = || {
        let names = p
            .variables
            .iter()
            .map(bela_core::display::to_str)
            .collect::<Vec<_>>()
            .join(", ");
        Error::InvalidArgument(format!(
            "{} is not a monomial with coefficient 1 in {names}",
            bela_core::display::to_str(&m)
        ))
    };
    if view::obstacle(&m, &p.variables).is_some() {
        return Err(not_monomial().into());
    }
    let poly = c.core.poly_new(&m, &p.variables, None)?;
    match c.core.poly_terms(&poly).as_slice() {
        [(exponents, k)] if k.is_one() => Ok(Selector::Monomial(exponents.clone())),
        _ => Err(not_monomial().into()),
    }
}

/// The selected term's exponents and coefficient: `None` exponents for an
/// end of the zero polynomial; a monomial absent from P has coefficient 0.
fn selected(c: &Ctx<'_>, a: &Args) -> Result<(Option<Vec<usize>>, Expr)> {
    let p = view::this(a)?;
    let which = selector(c, p, &a.value(1))?;
    let order = order::parse(c, a, 2)?;
    let all = terms(c, p)?;
    let end = |pick: Ordering| {
        all.iter()
            .reduce(|best, t| {
                if order.cmp(&t.0, &best.0) == pick {
                    t
                } else {
                    best
                }
            })
            .cloned()
    };
    let chosen = match which {
        Selector::Leading => end(Ordering::Greater),
        Selector::Trailing => end(Ordering::Less),
        Selector::Monomial(exponents) => {
            let k = all
                .iter()
                .find(|(e, _)| *e == exponents)
                .map_or_else(|| c.core.integer(0), |(_, k)| k.clone());
            return Ok((Some(exponents), k));
        }
    };
    Ok(match chosen {
        Some((e, k)) => (Some(e), k),
        None => (None, c.core.integer(0)),
    })
}

macro_rules! part {
    ($name:literal, $qualified:literal, $kernel:expr $(,)?) => {
        Op::method(
            $name,
            $qualified,
            "Polynomial",
            &[
                posonly("self", Ty::Any),
                posonly("selector", Ty::Any),
                kwonly("monomial_order", Ty::Any, Lit::Str("lex")),
            ],
            Ty::Any,
            $kernel,
        )
        .conventions(&[&order::MONOMIAL_ORDER])
    };
}

pub static COEFFICIENT: Op = part!(
    "Polynomial.coefficient",
    "sympy_bela.Polynomial.coefficient",
    |c, a| Ok(Value::Expr(selected(c, a)?.1)),
);

pub static TERM: Op = part!("Polynomial.term", "sympy_bela.Polynomial.term", |c, a| {
    let p = view::this(a)?;
    let (exponents, k) = selected(c, a)?;
    let e = match exponents {
        Some(exponents) => c
            .core
            .mul([k, monomial(c.core, &p.variables, &exponents)?])?,
        None => k,
    };
    p.same_variables(c.core, e, p.floor)
});

pub static MONOMIAL: Op = part!(
    "Polynomial.monomial",
    "sympy_bela.Polynomial.monomial",
    |c, a| {
        let p = view::this(a)?;
        let Some(exponents) = selected(c, a)?.0 else {
            return Err(Error::InvalidArgument(
                "the zero polynomial has no monomials, so no leading or trailing one".into(),
            )
            .into());
        };
        let m = monomial(c.core, &p.variables, &exponents)?;
        p.same_variables(c.core, m, Floor::Integers)
    }
);

pub static MONIC: Op = super::method!("Polynomial.monic", "sympy_bela.Polynomial.monic", |c, a| {
    let p = view::this(a)?;
    let poly = p.poly(c.core)?;
    if c.core.poly_is_zero(&poly) {
        return Err(Error::InvalidArgument("the zero polynomial has no monic form".into()).into());
    }
    let monic = c.core.poly_monic(&poly)?;
    p.same_variables(c.core, c.core.poly_as_expr(&monic), Floor::Rationals)
});
