//! `cls.eval(*args)`: the value SymPy's automatic evaluation gives
//! `cls(*args)`, or `None` to leave the application unevaluated.

use bela_core::{Context, Expr, Func, Node};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Kind, Lit};
use crate::value::Value;

pub mod combinatorial;
pub mod elementary;
pub mod special;

/// `<class>.eval(cls, ...)` of the class `$cls` in
/// `sympy.functions.<$module>`, with SymPy's parameters after `cls`.
macro_rules! fn_eval {
    ($stat:ident, $module:literal, $cls:literal, [$($param:expr),* $(,)?]) => {
        pub static $stat: Op = Op::method(
            concat!($cls, ".eval"),
            concat!("sympy.functions.", $module, ".", $cls, ".eval"),
            $cls,
            &[pos("cls", Ty::Any), $($param),*],
            Ty::Any,
            |ctx, a| crate::ops::functions::eval::eval(ctx, a, $cls),
        )
        .classmethod();
    };
}
pub(crate) use fn_eval;

/// The engine's evaluation of the function `cls` names (`own` for a
/// subclass) at the given arguments. An omitted or `None` optional
/// argument is not an argument (`zeta.eval(s)` is `zeta(s)`'s), except
/// `Heaviside.eval`'s `H0`, one half unless given.
pub fn eval(ctx: &Ctx<'_>, a: &Args, own: &'static str) -> Result<Value> {
    let Some(f) = super::class_func(ctx, &a.value(0), own) else {
        return Ok(Value::None);
    };
    let c = ctx.core;
    let mut values = Vec::new();
    for (i, p) in a.op.params.iter().enumerate().skip(1) {
        if matches!(p.kind, Kind::VarArgs | Kind::VarKwargs) {
            continue;
        }
        match a.given(i) {
            Some(v) if !v.is_none() => values.push(v.clone()),
            _ if matches!(p.default, Some(Lit::Name("1/2"))) => {
                values.push(Value::Expr(c.rational(1, 2)?));
            }
            _ => break,
        }
    }
    values.extend(a.varargs.iter().cloned());
    let args = values
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(match ctx.detached(|| evaluated(c, f, &args))? {
        Some(e) => Value::Expr(of_subclass(ctx, &a.value(0), e, &args)?),
        None => Value::None,
    })
}

/// The value `e` of a built-in function's `eval` at `args`, called on the
/// class `cls`: its new applications are of `cls` when that is a user's
/// subclass (`super().eval(-x)` is `-H(x)`), as those of `cls(...)` in
/// SymPy's `eval`.
fn of_subclass(ctx: &Ctx<'_>, cls: &Value, e: Expr, args: &[Expr]) -> Result<Expr> {
    if matches!(cls, Value::Class(_) | Value::Str(_)) || ctx.host.builtin_function(cls).is_some() {
        return Ok(e);
    }
    let held = vec![("evaluate".to_string(), Value::Bool(false))];
    let values = args.iter().cloned().map(Value::Expr).collect();
    let application = ctx.host.call_kw(cls, values, held)?;
    Ok(match &application {
        Value::Expr(own) if let Node::Apply(head, _) = own.node() => {
            ctx.core.rewrap_base_result(head, &e, args)
        }
        _ => e,
    })
}

/// `f.eval(*args)`. Some classes' `eval` build an application of their
/// own where the others give `None`: `frac.eval`, `RoundFunction.eval`
/// (`floor`, `ceiling`: every path returns, the last one
/// `cls(spart, evaluate=False)`) and `DiracDelta.eval` (of order zero)
/// return the unevaluated application, and `hyper.eval` a new `hyper`,
/// whose parameters `hyper.__new__` puts in order.
fn evaluated(c: &Context, f: Func, args: &[Expr]) -> bela_core::Result<Option<Expr>> {
    let Some(e) = c.func_eval(f, args)? else {
        return Ok(match f {
            Func::Frac | Func::Floor | Func::Ceiling => Some(c.func_unevaluated(f, args)?),
            Func::DiracDelta if args.get(1).is_none_or(Expr::is_zero) => {
                Some(c.func_unevaluated(f, &args[..1])?)
            }
            _ => None,
        });
    };
    if f == Func::Hyper
        && let Node::Func(Func::Hyper, parts) = e.node()
        && let [ap, bq, z] = &parts[..]
    {
        return c.hyper_new(ap.args(), bq.args(), z, true).map(Some);
    }
    Ok(Some(e))
}
