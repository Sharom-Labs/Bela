//! Shared-table operations of `sympy.solvers.diophantine.diophantine` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_solvers::prelude::PolysysContext as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use crate::NativeError;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::dict;
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varkw};
use crate::value::Value;
use bela_core::{Error, Node};
use bela_ode::ode;

fn optional_expr(c: &Ctx<'_>, value: &Value) -> Result<Option<bela_core::Expr>> {
    if value.is_none() {
        Ok(None)
    } else {
        c.sympify_expr(value).map(Some)
    }
}
fn strings(values: Vec<String>) -> Value {
    Value::Tuple(values.into_iter().map(|s| Value::str(&s)).collect())
}

/// `classify_diop(eq, _dict=True)`
pub static CLASSIFY_DIOP: Op = Op::function(
    "classify_diop",
    "sympy.solvers.diophantine.diophantine.classify_diop",
    &[
        pos("eq", Ty::Any),
        opt("_dict", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    classify_diop,
);

fn classify_diop(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eq = c.sympify_expr(&a.value(0))?;
    let (kind, data) = c.detached(|| c.core.classify_diop(&eq))?;
    let pairs = data
        .coeff
        .0
        .into_iter()
        .map(|(key, n)| {
            Ok((
                Value::Expr(key),
                Value::Expr(c.convert(&Value::Int(n.into()))?),
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let coefficients = if c.truthy(&a.value(1))? {
        Value::Dict(pairs)
    } else {
        let state = dict::new_default(Value::Builtin("int"));
        for (key, value) in pairs {
            dict::set_item(c, &state, key, value)?;
        }
        Value::Shared(state.object())
    };
    Ok(Value::Tuple(vec![
        Value::List(data.free_symbols.into_iter().map(Value::Expr).collect()),
        coefficients,
        Value::str(kind.name()),
    ]))
}

/// `solve_biquadratic(f, g, opt)`
pub static SOLVE_BIQUADRATIC: Op = Op::function(
    "solve_biquadratic",
    "sympy.solvers.polysys.solve_biquadratic",
    &[pos("f", Ty::Any), pos("g", Ty::Any), pos("opt", Ty::Any)],
    Ty::Any,
    solve_biquadratic,
);

fn solve_biquadratic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let poly = |v: Value| {
        c.poly_of(&v)?
            .map(|(p, _)| p)
            .ok_or_else(|| NativeError::from(Error::Type("expected Poly".into())))
    };
    let (f, g) = (poly(a.value(0))?, poly(a.value(1))?);
    match c.detached(|| c.core.solve_biquadratic(&f, &g))? {
        None => Err(NativeError::raised(
            c,
            "sympy.solvers.polysys",
            "SolveFailed",
            vec![],
        )),
        Some(None) => Ok(Value::None),
        Some(Some(rows)) => Ok(Value::List(
            rows.into_iter()
                .map(|row| Value::Tuple(row.into_iter().map(Value::Expr).collect()))
                .collect(),
        )),
    }
}

/// `classify_pde(eq, func=None, dict=False, *, prep=True, **kwargs)`
pub static CLASSIFY_PDE: Op = Op::function(
    "classify_pde",
    "sympy.solvers.pde.classify_pde",
    &[
        pos("eq", Ty::Any),
        opt("func", Ty::Any, Lit::None),
        opt("dict", Ty::Truthy, Lit::Bool(false)),
        kwonly("prep", Ty::Truthy, Lit::Bool(true)),
        varkw("kwargs"),
    ],
    Ty::Any,
    classify_pde,
);

fn classify_pde(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eq = c.sympify_expr(&a.value(0))?;
    let func = optional_expr(c, &a.value(1))?;
    let prep = c.truthy(&a.value(3))?;
    let result = c.detached(|| bela_pde::classify_pde(c.core, &eq, func.as_ref(), prep))?;
    if result.as_tuple || !c.truthy(&a.value(2))? {
        return Ok(strings(result.ordered.unwrap_or_default()));
    }
    let mut values = vec![(Value::str("order"), Value::int_u64(result.order as u64))];
    let Some(ordered) = result.ordered else {
        values.push((Value::str("default"), Value::None));
        return Ok(Value::Dict(values));
    };
    for (hint, m) in result.hints {
        values.push((
            Value::str(&hint),
            Value::Dict(m.map_or(vec![], |m| {
                vec![
                    (Value::str("b"), Value::Expr(m.b)),
                    (Value::str("c"), Value::Expr(m.c)),
                    (Value::str("d"), Value::Expr(m.d)),
                    (Value::str("e"), Value::Expr(m.e)),
                ]
            })),
        ));
    }
    values.push((
        Value::str("default"),
        result
            .default
            .map(|s| Value::str(&s))
            .unwrap_or(Value::None),
    ));
    values.push((Value::str("ordered_hints"), strings(ordered)));
    Ok(Value::Dict(values))
}

/// `infinitesimals(eq, func=None, order=None, hint='default', match=None)`
pub static INFINITESIMALS: Op = Op::function(
    "infinitesimals",
    "sympy.solvers.ode.lie_group.infinitesimals",
    &[
        pos("eq", Ty::Any),
        opt("func", Ty::Any, Lit::None),
        opt("order", Ty::Any, Lit::None),
        opt("hint", Ty::Str, Lit::Str("default")),
        opt("match", Ty::Any, Lit::None),
    ],
    Ty::Any,
    infinitesimals,
);

fn infinitesimals(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let eq = c.sympify_expr(&a.value(0))?;
    let func = match optional_expr(c, &a.value(1))? {
        Some(f) => f,
        None => c.detached(|| ode::preprocess(c.core, &eq, None))?.1,
    };
    let order_value = a.value(2);
    let order = if order_value.is_none() {
        None
    } else {
        Some(
            usize::try_from(c.index(&order_value, "order")?)
                .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?,
        )
    };
    let hint = c
        .string_value(&a.value(3))
        .ok_or_else(|| Error::Type("hint must be str".into()))?;
    let pairs = c.detached(|| {
        ode::lie_group::infinitesimals(c.core, &eq, Some(&func), order, &hint, None)
    })?;
    let Node::Apply(_, args) = func.node() else {
        return Err(Error::Type("func must be an applied function".into()).into());
    };
    let x = args
        .first()
        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
    let key = |name| {
        c.core.apply(
            &bela_core::function::FunctionHead::undefined(name, &[])?,
            &[x.clone(), func.clone()],
        )
    };
    let (xi, eta) = (key("xi")?, key("eta")?);
    Ok(Value::List(
        pairs
            .into_iter()
            .map(|(a, b)| {
                Value::Dict(vec![
                    (Value::Expr(xi.clone()), Value::Expr(a)),
                    (Value::Expr(eta.clone()), Value::Expr(b)),
                ])
            })
            .collect(),
    ))
}

crate::register_ops! {
    CLASSIFY_DIOP,
    SOLVE_BIQUADRATIC,
    CLASSIFY_PDE,
    INFINITESIMALS,
}
