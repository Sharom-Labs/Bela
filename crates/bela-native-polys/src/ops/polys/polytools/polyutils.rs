//! `dict_from_expr` and `parallel_dict_from_expr`
//! (`sympy.polys.polyutils`): the terms of expressions as dicts of
//! monomials, over the options processor and the engine's
//! `_parallel_dict_from_expr` (`bela_polytools::bridge::parallel_dict`).

#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::{Compound, Error, Expr, Node};
use bela_polytools::bridge::CoeffMode;
use bela_polytools::bridge::parallel_dict;

use super::options::Options;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::value::Value;

pub static DICT_FROM_EXPR: Op = Op::function(
    "dict_from_expr",
    "sympy.polys.polyutils.dict_from_expr",
    &[pos("expr", Ty::Any), varkw("args")],
    Ty::Any,
    |ctx, a| {
        let (mut reps, gens) = dicts(ctx, std::slice::from_ref(&a.value(0)), a)?;
        Ok(Value::Tuple(vec![reps.remove(0), gens]))
    },
);

pub static PARALLEL_DICT_FROM_EXPR: Op = Op::function(
    "parallel_dict_from_expr",
    "sympy.polys.polyutils.parallel_dict_from_expr",
    &[pos("exprs", Ty::Any), varkw("args")],
    Ty::Any,
    |ctx, a| {
        let exprs = a.value(0);
        let items = match &exprs {
            Value::List(xs) | Value::Tuple(xs) => Some(xs.clone()),
            _ => ctx.host.iter_items(&exprs, false)?,
        };
        let Some(items) = items else {
            return Err(NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(&exprs)
            ))));
        };
        let (reps, gens) = dicts(ctx, &items, a)?;
        Ok(Value::Tuple(vec![Value::List(reps), gens]))
    },
);

/// `_parallel_dict_from_expr(exprs, build_options(args))`: a dict per
/// expression (monomial tuples to coefficients) and the generators.
fn dicts(ctx: &Ctx<'_>, items: &[Value], a: &Args) -> Result<(Vec<Value>, Value)> {
    let opt = Options::build(ctx, &[], &a.varkw)?;
    let exprs = items
        .iter()
        .map(|v| expr_of(ctx, v))
        .collect::<Result<Vec<_>>>()?;
    let po = opt.poly_opts();
    let mode = if let Some(d) = po.domain.clone() {
        CoeffMode::Domain(d)
    } else if po.extension {
        CoeffMode::Algebraic
    } else if po.greedy == Some(false) {
        CoeffMode::Number
    } else {
        CoeffMode::Greedy
    };
    let core = ctx.core;
    let (reps, gens) = ctx.detached(|| parallel_dict(core, &exprs, &po.gens, &mode, po.expand))?;
    let mut out = Vec::with_capacity(reps.len());
    for rep in reps {
        let mut d: Vec<(Vec<bela_core::Integer>, Expr)> = vec![];
        for (m, c) in rep {
            match d.iter_mut().find(|(k, _)| *k == m) {
                Some((_, old)) => *old = core.add([old.clone(), c])?,
                None => d.push((m, c)),
            }
        }
        out.push(Value::Dict(
            d.into_iter()
                .map(|(m, c)| {
                    let key = m.into_iter().map(Value::Int).collect();
                    (Value::Tuple(key), Value::Expr(c))
                })
                .collect(),
        ));
    }
    Ok((
        out,
        Value::Tuple(gens.into_iter().map(Value::Expr).collect()),
    ))
}

/// An expression of `exprs`: `lhs - rhs` of an equation; SymPy's
/// `PolynomialError` for another `Boolean`.
fn expr_of(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    let e = ctx.convert(v)?;
    if let Node::Compound(Compound::Equality, ab) = e.node() {
        return Ok(ctx.core.sub(&ab[0], &ab[1])?);
    }
    if bela_printing::latex::kinds::is_boolean(&e)
        || bela_printing::latex::kinds::is_relational(&e)
    {
        return Err(NativeError::Core(Error::Polynomial(
            "expression must be of type Expr".into(),
        )));
    }
    Ok(e)
}

/// `expr_from_dict(rep, *gens)`: the sum of `coeff*g1**m1*...` over the
/// terms, a zero exponent leaving its generator out.
pub static EXPR_FROM_DICT: Op = Op::function(
    "expr_from_dict",
    "sympy.polys.polyutils.expr_from_dict",
    &[pos("rep", Ty::Any), varargs("gens", Ty::Expr)],
    Ty::Expr,
    |ctx, a| {
        let rep = a.value(0);
        let terms = match &rep {
            v if crate::object::dict::of(v).is_some() => {
                crate::object::dict::items(ctx, &crate::object::dict::of(v).unwrap())?
            }
            Value::Dict(items) => items.clone(),
            v => match ctx.host.items(v)? {
                Some(crate::Items::Mapping(items)) => items,
                _ => {
                    return Err(NativeError::Core(Error::Attribute(format!(
                        "'{}' object has no attribute 'items'",
                        ctx.host.type_name(v)
                    ))));
                }
            },
        };
        let gens = a.varargs_exprs(ctx)?;
        let mut result = Vec::with_capacity(terms.len());
        for (monom, coeff) in &terms {
            let exponents = match monom {
                Value::List(xs) | Value::Tuple(xs) => xs.clone(),
                v => ctx.host.iter_items(v, false)?.ok_or_else(|| {
                    NativeError::Core(Error::Type(format!(
                        "'{}' object is not iterable",
                        ctx.host.type_name(v)
                    )))
                })?,
            };
            let mut term = vec![ctx.convert(coeff)?];
            for (g, m) in gens.iter().zip(&exponents) {
                let m = ctx.convert(m)?;
                if !m.is_zero() {
                    term.push(ctx.core.pow(g, &m)?);
                }
            }
            result.push(ctx.core.mul(term)?);
        }
        Ok(Value::Expr(ctx.core.add(result)?))
    },
);
