//! `square_free_part()`, `square_free_factors()`, `discriminant()` and
//! `resultant(Q)`.
//!
//! With several variables, the variable to eliminate is positional, as in
//! `P.degree(x)`; the result is an expression in the remaining variables.

use bela_core::{Error, Expr};
use bela_polytools::poly::Poly;
use bela_polytools::prelude::*;

use super::arithmetic::{operand, union};
use super::view;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};

/// The variable to eliminate: the only one, or the one given.
fn eliminated(c: &Ctx<'_>, variables: &[Expr], given: &Value, what: &str) -> Result<Expr> {
    if given.is_none() {
        return match variables {
            [x] => Ok(x.clone()),
            _ => Err(Error::InvalidArgument(format!(
                "{what} of a polynomial in several variables needs the variable to eliminate, \
                 as in {what}(x)"
            ))
            .into()),
        };
    }
    let x = c.convert(given)?;
    if !variables.contains(&x) {
        return Err(Error::InvalidArgument(format!(
            "{} is not a variable of this polynomial",
            bela_core::display::to_str(&x)
        ))
        .into());
    }
    Ok(x)
}

/// `x` first, then the others in order.
fn leading_with(x: &Expr, variables: &[Expr]) -> Vec<Expr> {
    let mut out = vec![x.clone()];
    out.extend(variables.iter().filter(|v| *v != x).cloned());
    out
}

/// An eliminant is a scalar expression, regardless of its free variables.
fn eliminant(c: &Ctx<'_>, result: std::result::Result<Poly, Expr>) -> Value {
    Value::Expr(match result {
        Ok(p) => c.core.poly_as_expr(&p),
        Err(e) => e,
    })
}

pub static DISCRIMINANT: Op = Op::method(
    "Polynomial.discriminant",
    "sympy_bela.Polynomial.discriminant",
    "Polynomial",
    &[pos("self", Ty::Any), opt("variable", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| {
        let p = view::this(a)?;
        let x = eliminated(c, &p.variables, &a.value(1), "discriminant")?;
        let order = leading_with(&x, &p.variables);
        let poly = c.core.poly_new(&p.expression, &order, None)?;
        let d = c.core.poly_discriminant(&poly)?;
        Ok(eliminant(c, d))
    },
);

pub static RESULTANT: Op = Op::method(
    "Polynomial.resultant",
    "sympy_bela.Polynomial.resultant",
    "Polynomial",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        opt("variable", Ty::Any, Lit::None),
    ],
    Ty::Any,
    resultant,
);

fn resultant(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = view::this(a)?;
    let q = operand(c, &a.value(1))?
        .ok_or_else(|| Error::Type("resultant needs a polynomial".into()))?;
    let variables = match &q.view {
        Some((vars, _)) => union(&p.variables, vars),
        None => p.variables.clone(),
    };
    let x = eliminated(c, &variables, &a.value(2), "resultant")?;
    let order = leading_with(&x, &variables);
    let polys = c
        .core
        .parallel_polys(&[p.expression.clone(), q.expression.clone()], &order)?
        .ok_or_else(|| Error::InvalidArgument("resultant needs polynomial operands".into()))?;
    let core = c.core;
    let r = c.detached(|| core.poly_resultant(&polys[0], &polys[1]))?;
    Ok(eliminant(c, r))
}

pub static SQUARE_FREE_PART: Op = super::method!(
    "Polynomial.square_free_part",
    "sympy_bela.Polynomial.square_free_part",
    |c, a| {
        let p = view::this(a)?;
        let poly = p.poly(c.core)?;
        if c.core.poly_is_zero(&poly) {
            return p.same_variables(c.core, c.core.integer(0), p.floor);
        }
        let part = c.core.poly_sqf_part(&poly)?;
        p.same_variables(c.core, c.core.poly_as_expr(&part), p.floor)
    },
);

pub static SQUARE_FREE_FACTORS: Op = super::method!(
    "Polynomial.square_free_factors",
    "sympy_bela.Polynomial.square_free_factors",
    |c, a| {
        let p = view::this(a)?;
        let poly = p.poly(c.core)?;
        if c.core.poly_is_zero(&poly) {
            return Err(Error::InvalidArgument(
                "the zero polynomial has no square-free factorization".into(),
            )
            .into());
        }
        let (content, factors) = c.core.poly_sqf_list_pub(&poly)?;
        let mut out = Vec::with_capacity(factors.len() + 1);
        if !content.is_one() {
            out.push((p.same_variables(c.core, content, p.floor)?, Value::int(1)));
        }
        for (f, k) in factors {
            let f = p.same_variables(c.core, c.core.poly_as_expr(&f), p.floor)?;
            out.push((f, Value::int(k as i64)));
        }
        Ok(Value::Dict(out))
    },
);
