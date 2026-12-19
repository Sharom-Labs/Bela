//! `imageset(*args)` (`sympy.sets.sets`): the image of sets under a
//! function, given as `imageset(Lambda(x, f), s)`, `imageset(x, f, s)` or
//! `imageset(callable, s)`.
//!
//! SymPy's argument reading natively, over the engine's image
//! (`Context::imageset`). A callable that is not a `Lambda` becomes one as
//! SymPy builds it: its parameter names from the host
//! ([`Host::callable_parameters`](crate::Host::callable_parameters)), each
//! made unique against `f(*dummies)`, and the body `f(*symbols)`.
#[allow(unused_imports)]
use bela_sets::prelude::*;

use bela_core::{Error, Expr, Node};

use crate::bind::Args;
use crate::context::{Ctx, ParamSpec};
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, varargs};
use crate::value::Value;

pub static IMAGESET: Op = Op::function(
    "imageset",
    "sympy.sets.sets.imageset",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    imageset,
);

fn imageset(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = &a.varargs;
    if args.len() < 2 {
        return Err(value_error(format!(
            "imageset expects at least 2 args, got: {}",
            args.len()
        )));
    }
    let symbol_or_tuple = match &args[0] {
        Value::Tuple(_) => true,
        Value::Expr(e) => matches!(e.node(), Node::Symbol(_)),
        _ => false,
    };
    let (f, sets) = if symbol_or_tuple && args.len() > 2 {
        (Value::Expr(lambda(ctx, &args[0], &args[1])?), &args[2..])
    } else {
        (args[0].clone(), &args[1..])
    };
    let f = match &f {
        Value::Expr(e) if bela_core::lambda::is_lambda(e) => e.clone(),
        _ => match ctx.host.callable_parameters(&f)? {
            Some(spec) => from_callable(ctx, &f, spec)?,
            None => {
                return Err(NativeError::Core(Error::Type(format!(
                    "\nexpecting lambda, Lambda, or FunctionClass, not '{}'.",
                    ctx.host.func_name(&f)
                ))));
            }
        },
    };
    let mut set_list = Vec::with_capacity(sets.len());
    for s in sets {
        match s {
            Value::Expr(e)
                if ctx
                    .host
                    .instances(std::slice::from_ref(e), &[Value::Class("Set".into())])?[0] =>
            {
                set_list.push(e.clone());
            }
            _ => {
                let names: Vec<String> = sets
                    .iter()
                    .map(|s| format!("'{}'", ctx.host.func_name(s)))
                    .collect();
                return Err(value_error(format!(
                    "arguments after mapping should be sets, not [{}]",
                    names.join(", ")
                )));
            }
        }
    }
    Ok(Value::Expr(ctx.core.imageset(&f, set_list)?))
}

fn value_error(m: String) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m))
}

/// `Lambda(signature, expr)`: both sympified, a `TypeError` of the
/// signature check being SymPy's `BadSignatureError`.
fn lambda(ctx: &Ctx<'_>, signature: &Value, expr: &Value) -> Result<Expr> {
    let sig = ctx.sympify_expr(signature)?;
    let body = ctx.sympify_expr(expr)?;
    ctx.core.lambda_new(&sig, &body).map_err(|e| match e {
        Error::Type(m) => NativeError::Core(Error::BadSignature(m)),
        e => NativeError::Core(e),
    })
}

/// SymPy's `Lambda` of a callable `f`:
///
/// ```python
/// dexpr = _sympify(f(*[Dummy() for i in s]))
/// var = tuple(uniquely_named_symbol(Symbol(i), dexpr) for i in s)
/// f = Lambda(var, f(*var))
/// ```
fn from_callable(ctx: &Ctx<'_>, f: &Value, spec: ParamSpec) -> Result<Expr> {
    let names = match spec {
        ParamSpec::Nargs(1) => vec!["x".to_string()],
        ParamSpec::Nargs(0) => vec![],
        // `s = [Symbol('x1'), ...]`, then `Symbol(i)` of a symbol.
        ParamSpec::Nargs(_) => {
            return Err(NativeError::Core(Error::Type(
                "name should be a string, not <class 'sympy.core.symbol.Symbol'>".into(),
            )));
        }
        ParamSpec::Names(names) => names,
    };
    let dummies = names
        .iter()
        .map(|_| Ok(Value::Expr(ctx.core.dummy(None, &[], None)?)))
        .collect::<Result<Vec<_>>>()?;
    let dexpr = ctx.strict_sympify(&ctx.call_value(f, dummies)?)?;
    let var: Vec<Expr> = names
        .iter()
        .map(|n| ctx.core.uniquely_named_symbol_pub(n, &dexpr))
        .collect();
    let body = ctx.call_value(f, var.iter().cloned().map(Value::Expr).collect())?;
    let body = ctx.sympify_expr(&body)?;
    let sig = ctx.core.tuple(&var)?;
    ctx.core.lambda_new(&sig, &body).map_err(|e| match e {
        Error::Type(m) => NativeError::Core(Error::BadSignature(m)),
        e => NativeError::Core(e),
    })
}
