//! `sympy.physics.vector`'s `dynamicsymbols`: undefined functions of time.
//!
//! SymPy's function object carries two settings callers reassign,
//! `dynamicsymbols._t` (the time symbol, initially `Symbol('t')`) and
//! `dynamicsymbols._str` (the derivative mark of the vector printers,
//! initially `"'"`): the kernel reads them with [`Host::op_attribute`]
//! (see [`crate::attrs`]).
//!
//! [`Host::op_attribute`]: crate::Host::op_attribute

use bela_core::Error;
use bela_core::raw::as_function_class;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::matrix_support::run_op;
use crate::value::Value;

pub static DYNAMICSYMBOLS: Op = Op::function(
    "dynamicsymbols",
    "sympy.physics.vector.functions.dynamicsymbols",
    &[
        pos("names", Ty::Any),
        opt("level", Ty::Any, Lit::Int(0)),
        varkw("assumptions"),
    ],
    Ty::Any,
    dynamicsymbols,
)
// A Python function object with attributes (`_t`, `_str`).
.default_object();

/// `dynamicsymbols._t`: the time symbol.
pub fn time_symbol(ctx: &Ctx<'_>) -> Result<Value> {
    match ctx.host.op_attribute(&DYNAMICSYMBOLS, "_t")? {
        Some(t) => Ok(t),
        None => Ok(Value::Expr(ctx.core.symbol("t"))),
    }
}

/// `len([t] * level)`: Python's list repetition (an integer or an object
/// with `__index__`; a negative count repeats nothing).
fn repetitions(ctx: &Ctx<'_>, level: &Value) -> Result<usize> {
    let n = match level {
        Value::Int(i) => i.to_i64(),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Expr(e) => match e.as_number() {
            Some(bela_core::Number::Integer(i)) => i.to_i64(),
            _ => return Err(not_int(ctx, level)),
        },
        _ => return Err(not_int(ctx, level)),
    };
    let n = n.ok_or_else(|| {
        NativeError::Core(Error::Overflow(
            "cannot fit 'int' into an index-sized integer".into(),
        ))
    })?;
    Ok(usize::try_from(n).unwrap_or(0))
}

fn not_int(ctx: &Ctx<'_>, v: &Value) -> NativeError {
    NativeError::Core(Error::Type(format!(
        "can't multiply sequence by non-int of type '{}'",
        ctx.host.type_name(v)
    )))
}

/// `reduce(diff, [t] * level, f(t))`.
fn of_time(ctx: &Ctx<'_>, f: &Value, t: &Value, level: usize) -> Result<Value> {
    let mut v = match f {
        Value::Expr(e) if as_function_class(e).is_some() => {
            let class = as_function_class(e).expect("a function class");
            Value::Expr(class.apply(ctx.core, &[ctx.sympify_expr(t)?])?)
        }
        _ => ctx.host.call(f, vec![t.clone()])?,
    };
    for _ in 0..level {
        v = run_op(ctx, &crate::ops::calculus::DIFF, vec![v, t.clone()], vec![])?;
    }
    Ok(v)
}

/// `dynamicsymbols(names, level=0, **assumptions)`: `symbols(names,
/// cls=Function, **assumptions)`, each applied to `dynamicsymbols._t` and
/// differentiated `level` times; a list for several names.
fn dynamicsymbols(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.varkw.iter().any(|(k, _)| k == "cls") {
        return Err(NativeError::Core(Error::Type(
            "sympy.core.symbol.symbols() got multiple values for keyword argument 'cls'".into(),
        )));
    }
    let mut keywords: Vec<(&str, Value)> = vec![("cls", Value::Class("Function".into()))];
    keywords.extend(a.varkw.iter().map(|(k, v)| (k.as_str(), v.clone())));
    let esses = run_op(
        ctx,
        &crate::ops::symbols::SYMBOLS,
        vec![a.value(0)],
        keywords,
    )?;
    let t = time_symbol(ctx)?;
    let level = a.value(1);
    match esses {
        Value::Tuple(fs) | Value::List(fs) | Value::Set(fs) => {
            // `[reduce(...) for e in esses]`: `[t] * level` per element.
            let mut out = Vec::with_capacity(fs.len());
            for f in &fs {
                let n = repetitions(ctx, &level)?;
                out.push(of_time(ctx, f, &t, n)?);
            }
            Ok(Value::List(out))
        }
        f => {
            let n = repetitions(ctx, &level)?;
            of_time(ctx, &f, &t, n)
        }
    }
}
