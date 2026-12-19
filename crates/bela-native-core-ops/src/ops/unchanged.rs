//! `unchanged(func, *args)` (`sympy.core.expr`): whether `func(*args)`
//! stays unevaluated, with the same arguments.
//!
//! SymPy's
//!
//! ```python
//! f = func(*args)
//! return f.func == func and f.args == args
//! ```
//!
//! A host callable (a Python class) is called and compared by the host
//! (`==` of the classes, of the argument tuples). A class value (C's
//! `bela_val_class("cos")`) of a built-in function is applied natively,
//! and its result compared by class name and by its arguments, each equal
//! to the given one sympified (as `Basic.__eq__` compares).

use bela_core::{Error, Func};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos, varargs};
use crate::value::Value;

pub static UNCHANGED: Op = Op::function(
    "unchanged",
    "sympy.core.expr.unchanged",
    &[pos("func", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    unchanged,
);

fn unchanged(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let func = a.value(0);
    let args = a.varargs.clone();
    if let Value::Class(name) = &func {
        return native(ctx, name, &args).map(Value::Bool);
    }
    // The host's class of a built-in function applied to expressions: the
    // same call and comparisons, natively.
    if args.iter().all(|a| matches!(a, Value::Expr(_)))
        && let Some(f) = ctx.host.builtin_function(&func)
        && !matches!(f, Func::Transpose | Func::Conjugate | Func::Adjoint)
    {
        return applied(ctx, f, &args).map(Value::Bool);
    }
    let f = ctx.host.call(&func, args.clone())?;
    let head = ctx.host.get_method(&f, "func")?;
    if !ctx.host.eq(&head, &func)? {
        return Ok(Value::Bool(false));
    }
    let fargs = ctx.host.get_method(&f, "args")?;
    Ok(Value::Bool(ctx.host.eq(&fargs, &Value::Tuple(args))?))
}

/// `unchanged` of a built-in function class by name.
fn native(ctx: &Ctx<'_>, name: &str, args: &[Value]) -> Result<bool> {
    let Some(f) = Func::from_name(name) else {
        return Err(NativeError::Core(Error::Unsupported(format!(
            "calling the class {name} natively"
        ))));
    };
    applied(ctx, f, args)
}

/// `unchanged(f, *args)` of the built-in function `f`: applied to the
/// sympified arguments, the result's class compared with `f` and its
/// arguments with the sympified ones (as `Basic.__eq__` compares).
fn applied(ctx: &Ctx<'_>, f: Func, args: &[Value]) -> Result<bool> {
    let xs = args
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let r = ctx.core.func(f, &xs)?;
    let same_class = match r.node() {
        bela_core::Node::Func(g, _) => *g == f,
        _ => bela_printing::mro::mro(&r).first() == Some(&f.name()),
    };
    Ok(same_class && bela_core::order::sympy_args(&r) == xs)
}
