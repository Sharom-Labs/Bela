//! `f.taylor_term(n, x, *previous_terms)`: the term of degree `n` of the
//! function's Maclaurin series (of `log(1 + x)` for `log`), a static
//! method of each class that has a series of its own.

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos, varargs};
use crate::value::Value;

macro_rules! fn_taylor_term {
    ($stat:ident, $module:literal, $cls:literal) => {
        pub static $stat: Op = Op::method(
            concat!($cls, ".taylor_term"),
            concat!("sympy.functions.", $module, ".", $cls, ".taylor_term"),
            $cls,
            &[
                pos("n", Ty::Any),
                pos("x", Ty::Expr),
                varargs("previous_terms", Ty::Expr),
            ],
            Ty::Expr,
            |ctx, a| taylor_term(ctx, a, $cls),
        )
        .staticmethod();
    };
}

/// The engine's term for the function named `name`; the last previous
/// term (the one SymPy's recurrences use) speeds it up.
fn taylor_term(ctx: &Ctx<'_>, a: &Args, name: &'static str) -> Result<Value> {
    let n = a.int(ctx, 0)?;
    let x = a.expr(ctx, 1)?;
    let previous = a.varargs_exprs(ctx)?;
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| {
        c.taylor_term_of(name, n, &x, previous.last())
    })?))
}

fn_taylor_term!(TAYLOR_TERM_EXP, "elementary.exponential", "exp");
fn_taylor_term!(TAYLOR_TERM_LOG, "elementary.exponential", "log");
fn_taylor_term!(TAYLOR_TERM_SINH, "elementary.hyperbolic", "sinh");
fn_taylor_term!(TAYLOR_TERM_COSH, "elementary.hyperbolic", "cosh");
fn_taylor_term!(TAYLOR_TERM_TANH, "elementary.hyperbolic", "tanh");
fn_taylor_term!(TAYLOR_TERM_COTH, "elementary.hyperbolic", "coth");
fn_taylor_term!(TAYLOR_TERM_CSCH, "elementary.hyperbolic", "csch");
fn_taylor_term!(TAYLOR_TERM_SECH, "elementary.hyperbolic", "sech");
fn_taylor_term!(TAYLOR_TERM_ASINH, "elementary.hyperbolic", "asinh");
fn_taylor_term!(TAYLOR_TERM_ACOSH, "elementary.hyperbolic", "acosh");
fn_taylor_term!(TAYLOR_TERM_ATANH, "elementary.hyperbolic", "atanh");
fn_taylor_term!(TAYLOR_TERM_ACOTH, "elementary.hyperbolic", "acoth");
fn_taylor_term!(TAYLOR_TERM_ASECH, "elementary.hyperbolic", "asech");
fn_taylor_term!(TAYLOR_TERM_ACSCH, "elementary.hyperbolic", "acsch");
fn_taylor_term!(TAYLOR_TERM_SIN, "elementary.trigonometric", "sin");
fn_taylor_term!(TAYLOR_TERM_COS, "elementary.trigonometric", "cos");
fn_taylor_term!(TAYLOR_TERM_TAN, "elementary.trigonometric", "tan");
fn_taylor_term!(TAYLOR_TERM_COT, "elementary.trigonometric", "cot");
fn_taylor_term!(TAYLOR_TERM_SEC, "elementary.trigonometric", "sec");
fn_taylor_term!(TAYLOR_TERM_CSC, "elementary.trigonometric", "csc");
fn_taylor_term!(TAYLOR_TERM_ASIN, "elementary.trigonometric", "asin");
fn_taylor_term!(TAYLOR_TERM_ACOS, "elementary.trigonometric", "acos");
fn_taylor_term!(TAYLOR_TERM_ATAN, "elementary.trigonometric", "atan");
fn_taylor_term!(TAYLOR_TERM_ACOT, "elementary.trigonometric", "acot");
fn_taylor_term!(TAYLOR_TERM_ASEC, "elementary.trigonometric", "asec");
fn_taylor_term!(TAYLOR_TERM_ACSC, "elementary.trigonometric", "acsc");
fn_taylor_term!(TAYLOR_TERM_AIRYAI, "special.bessel", "airyai");
fn_taylor_term!(TAYLOR_TERM_AIRYBI, "special.bessel", "airybi");
fn_taylor_term!(TAYLOR_TERM_ERF, "special.error_functions", "erf");
fn_taylor_term!(TAYLOR_TERM_ERFC, "special.error_functions", "erfc");
fn_taylor_term!(TAYLOR_TERM_ERFI, "special.error_functions", "erfi");
fn_taylor_term!(TAYLOR_TERM_FRESNELS, "special.error_functions", "fresnels");
fn_taylor_term!(TAYLOR_TERM_FRESNELC, "special.error_functions", "fresnelc");
