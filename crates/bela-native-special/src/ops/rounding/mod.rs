//! `Expr.round(n=None)`: the engine's `Context::expr_round` (SymPy's
//! algorithm, ties to even), with SymPy's reading of `n` (`as_int(n or
//! 0)`, checked where SymPy checks it).

use bela_core::Integer;
use bela_core::{Error, Expr, Node, Special};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static EXPR_ROUND: Op = Op::method(
    "Expr.round",
    "sympy.core.expr.Expr.round",
    "Expr",
    &[pos("self", Ty::Basic), opt("n", Ty::Any, Lit::None)],
    Ty::Expr,
    round,
);

/// `as_int(n)` (strict): an `int` or an object with `__index__`, not a
/// `bool`.
fn as_int(ctx: &Ctx<'_>, n: &Value) -> Result<Integer> {
    let bad = || {
        Ok::<_, NativeError>(NativeError::Core(Error::InvalidArgument(format!(
            "{} is not an integer",
            ctx.host.to_str(n)?
        ))))
    };
    match n {
        Value::Int(i) => Ok(i.clone()),
        Value::Expr(e) => match e.as_number() {
            Some(bela_core::Number::Integer(i)) => Ok(i.clone()),
            _ => Err(bad()?),
        },
        _ => Err(bad()?),
    }
}

/// `x.round(n)` for an expression `x`.
pub fn round_expr(ctx: &Ctx<'_>, x: &Expr, n: &Value) -> Result<Value> {
    let digits = match n {
        Value::None => Ok(None),
        n if !ctx.truthy(n)? => Ok(Some(Integer::from(0))),
        n => as_int(ctx, n).map(Some),
    };
    let digits = match digits {
        Ok(d) => d,
        // SymPy reads `n` after the checks that return or raise first.
        Err(e) => {
            if !bela_core::assume::is_number(x) {
                return Err(NativeError::Core(Error::Type(
                    "Cannot round symbolic expression".into(),
                )));
            }
            let illegal = matches!(
                x.node(),
                Node::Special(
                    Special::NaN
                        | Special::Infinity
                        | Special::NegativeInfinity
                        | Special::ComplexInfinity
                )
            );
            if illegal || x.as_number().is_some_and(bela_core::Number::is_zero) {
                return Ok(Value::Expr(x.clone()));
            }
            return Err(e);
        }
    };
    Ok(Value::Expr(ctx.core.expr_round(x, digits.as_ref())?))
}

/// `Expr.round(self, n=None)`.
fn round(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = a.basic(ctx, 0)?;
    round_expr(ctx, &x, &a.value(1))
}

static ROUND: crate::kernel::RoundExpr = round_expr;
static ROUND_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "sympy_bela.round_expr/v1",
    value: &ROUND,
};
static ROUND_EXTENSIONS: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&ROUND_SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { ROUND_EXTENSIONS }
