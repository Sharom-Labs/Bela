//! `sympy.logic.algorithms.dpll`'s helpers (`dpll`, `find_pure_symbol`,
//! `find_unit_clause`, `unit_propagate`, `pl_true_int_repr` and the
//! `int_repr` forms), `sympy.logic.boolalg.to_int_repr`, over
//! `bela_logic::sat::dpll`.
//!
//! The clauses of the integer forms are Python sets of ints: they are read
//! in the host's iteration order and returned as sets in the order CPython
//! iterates them (`bela_core::python_hash`).
use bela_logic::prelude::SatDpllExprContext as _;
#[allow(unused_imports)]
use bela_logic::prelude::*;

use bela_core::{Error, Expr, Integer};
use bela_logic::sat::dpll::Model;
use bela_logic::sat::dpll::{self};

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

fn type_error(m: String) -> NativeError {
    NativeError::Core(Error::Type(m))
}

/// The items of an iterable argument, in its iteration order.
pub fn iter_values(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) | Value::FrozenSet(xs) => {
            Ok(xs.clone())
        }
        Value::Dict(kv) => Ok(kv.iter().map(|(k, _)| k.clone()).collect()),
        _ => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            type_error(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            ))
        }),
    }
}

fn exprs(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    iter_values(ctx, v)?
        .iter()
        .map(|x| ctx.sympify_expr(x))
        .collect()
}

fn int(ctx: &Ctx<'_>, v: &Value) -> Result<Integer> {
    match v {
        Value::Int(i) => Ok(i.clone()),
        Value::Bool(b) => Ok(Integer::from(i64::from(*b))),
        _ => ctx.host.int(v),
    }
}

fn ints(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Integer>> {
    iter_values(ctx, v)?.iter().map(|x| int(ctx, x)).collect()
}

fn int_clauses(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Vec<Integer>>> {
    iter_values(ctx, v)?.iter().map(|c| ints(ctx, c)).collect()
}

/// A model `dict`'s `(key, value)` items, in its order.
fn mapping(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<(Value, Value)>> {
    match ctx.items(v)? {
        Some(Items::Mapping(kv)) => Ok(kv),
        _ => Err(type_error(format!(
            "'{}' object is not a mapping",
            ctx.host.type_name(v)
        ))),
    }
}

fn expr_model(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<(Expr, bool)>> {
    mapping(ctx, v)?
        .iter()
        .map(|(k, x)| Ok((ctx.sympify_expr(k)?, ctx.truthy(x)?)))
        .collect()
}

fn int_model(ctx: &Ctx<'_>, v: &Value) -> Result<Model> {
    Ok(Model(
        mapping(ctx, v)?
            .iter()
            .map(|(k, x)| Ok((int(ctx, k)?, ctx.truthy(x)?)))
            .collect::<Result<_>>()?,
    ))
}

fn int_set(c: Vec<i64>) -> Value {
    Value::Set(c.into_iter().map(Value::int).collect())
}

/// `(P, value)`, or `(None, None)`.
fn pair(r: Option<(Value, bool)>) -> Value {
    match r {
        Some((p, v)) => Value::Tuple(vec![p, Value::Bool(v)]),
        None => Value::Tuple(vec![Value::None, Value::None]),
    }
}

/// A model `dict`, or `False`.
fn model_or_false(m: Option<Vec<(Value, bool)>>) -> Value {
    match m {
        Some(kv) => Value::Dict(kv.into_iter().map(|(k, v)| (k, Value::Bool(v))).collect()),
        None => Value::Bool(false),
    }
}

/// Whether the argument is a Python `set` or `frozenset` (a host set
/// included).
fn is_set(ctx: &Ctx<'_>, v: &Value) -> bool {
    match v {
        Value::Set(_) | Value::FrozenSet(_) => true,
        Value::Foreign(_) => matches!(ctx.items(v), Ok(Some(Items::Set(_)))),
        _ => false,
    }
}

pub static DPLL: Op = Op::function(
    "dpll.dpll",
    "sympy.logic.algorithms.dpll.dpll",
    &[
        pos("clauses", Ty::Any),
        pos("symbols", Ty::Any),
        pos("model", Ty::Any),
    ],
    Ty::Any,
    |ctx, a: &Args| {
        let (cs, ss) = (exprs(ctx, &a.value(0))?, exprs(ctx, &a.value(1))?);
        let m = expr_model(ctx, &a.value(2))?;
        let core = ctx.core;
        let r = ctx.detached(|| core.dpll(cs, ss, m))?;
        Ok(model_or_false(r.map(|m| {
            m.into_iter().map(|(k, v)| (Value::Expr(k), v)).collect()
        })))
    },
);

pub static DPLL_INT_REPR: Op = Op::function(
    "dpll.dpll_int_repr",
    "sympy.logic.algorithms.dpll.dpll_int_repr",
    &[
        pos("clauses", Ty::Any),
        pos("symbols", Ty::Any),
        pos("model", Ty::Any),
    ],
    Ty::Any,
    |ctx, a: &Args| {
        let cs = int_clauses(ctx, &a.value(0))?;
        let ss = ints(ctx, &a.value(1))?;
        let m = int_model(ctx, &a.value(2))?;
        let r = ctx.detached_value(|| dpll::dpll_int_repr(cs, ss.into_iter().collect(), m))?;
        Ok(model_or_false(r.map(|m| {
            m.0.into_iter().map(|(k, v)| (Value::Int(k), v)).collect()
        })))
    },
);

pub static FIND_PURE_SYMBOL: Op = Op::function(
    "dpll.find_pure_symbol",
    "sympy.logic.algorithms.dpll.find_pure_symbol",
    &[pos("symbols", Ty::Any), pos("unknown_clauses", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let (ss, cs) = (exprs(ctx, &a.value(0))?, exprs(ctx, &a.value(1))?);
        let r = ctx.core.find_pure_symbol(&ss, &cs)?;
        Ok(pair(r.map(|(s, v)| (Value::Expr(s), v))))
    },
);

pub static FIND_PURE_SYMBOL_INT_REPR: Op = Op::function(
    "dpll.find_pure_symbol_int_repr",
    "sympy.logic.algorithms.dpll.find_pure_symbol_int_repr",
    &[pos("symbols", Ty::Any), pos("unknown_clauses", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let symbols = a.value(0);
        let ss = ints(ctx, &symbols)?;
        let cs = int_clauses(ctx, &a.value(1))?;
        let r = dpll::find_pure_symbol_int_repr(&ss, &cs, is_set(ctx, &symbols));
        Ok(pair(r.map(|(s, v)| (Value::Int(s), v))))
    },
)
.fast(crate::op::Fast::Sets(
    crate::op::SetFast::FindPureSymbolIntRepr,
));

pub static FIND_UNIT_CLAUSE: Op = Op::function(
    "dpll.find_unit_clause",
    "sympy.logic.algorithms.dpll.find_unit_clause",
    &[pos("clauses", Ty::Any), pos("model", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let cs = exprs(ctx, &a.value(0))?;
        let m = expr_model(ctx, &a.value(1))?;
        let r = ctx.core.find_unit_clause(&cs, &m)?;
        Ok(pair(r.map(|(s, v)| (Value::Expr(s), v))))
    },
);

pub static FIND_UNIT_CLAUSE_INT_REPR: Op = Op::function(
    "dpll.find_unit_clause_int_repr",
    "sympy.logic.algorithms.dpll.find_unit_clause_int_repr",
    &[pos("clauses", Ty::Any), pos("model", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let cs = int_clauses(ctx, &a.value(0))?;
        // `set(model)`: only the keys are read.
        let keys = ints(ctx, &a.value(1))?;
        let m = Model(keys.into_iter().map(|k| (k, true)).collect());
        let r = dpll::find_unit_clause_int_repr(&cs, &m);
        Ok(pair(r.map(|(s, v)| (Value::Int(s), v))))
    },
);

pub static UNIT_PROPAGATE: Op = Op::function(
    "dpll.unit_propagate",
    "sympy.logic.algorithms.dpll.unit_propagate",
    &[pos("clauses", Ty::Any), pos("symbol", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let cs = exprs(ctx, &a.value(0))?;
        let s = ctx.sympify_expr(&a.value(1))?;
        let r = ctx.core.unit_propagate(&cs, &s)?;
        Ok(Value::List(r.into_iter().map(Value::Expr).collect()))
    },
);

pub static UNIT_PROPAGATE_INT_REPR: Op = Op::function(
    "dpll.unit_propagate_int_repr",
    "sympy.logic.algorithms.dpll.unit_propagate_int_repr",
    &[pos("clauses", Ty::Any), pos("s", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let cs = int_clauses(ctx, &a.value(0))?;
        let s = int(ctx, &a.value(1))?;
        // `[clause - {-s} for clause in clauses if s not in clause]`: each
        // new set holds the clause's other literals in the clause's order,
        // the order its small sets are built in (a host rebuilds the set by
        // adding them, which reproduces CPython's table).
        let negated = s.neg();
        let r = cs
            .into_iter()
            .filter(|c| !c.contains(&s))
            .map(|c| Value::Set(c.into_iter().filter(|l| *l != negated).map(Value::Int).collect()))
            .collect();
        Ok(Value::List(r))
    },
)
.fast(crate::op::Fast::Sets(
    crate::op::SetFast::UnitPropagateIntRepr,
));

pub static PL_TRUE_INT_REPR: Op = Op::function(
    "dpll.pl_true_int_repr",
    "sympy.logic.algorithms.dpll.pl_true_int_repr",
    &[
        pos("clause", Ty::Any),
        opt("model", Ty::Any, Lit::EmptyDict),
    ],
    Ty::Any,
    |ctx, a: &Args| {
        let clause = ints(ctx, &a.value(0))?;
        let m = int_model(ctx, &a.value(1))?;
        Ok(match dpll::pl_true_int_repr(&clause, &m) {
            Some(b) => Value::Bool(b),
            None => Value::None,
        })
    },
);

pub static TO_INT_REPR: Op = Op::function(
    "to_int_repr",
    "sympy.logic.boolalg.to_int_repr",
    &[pos("clauses", Ty::Any), pos("symbols", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let (cs, ss) = (exprs(ctx, &a.value(0))?, exprs(ctx, &a.value(1))?);
        let r = ctx.core.to_int_repr(&cs, &ss)?;
        Ok(Value::List(r.into_iter().map(int_set).collect()))
    },
);
