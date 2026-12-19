//! `f(x).as_real_imag(deep=True, **hints)` and `f(x).period(symbol=None)`
//! of the classes SymPy declares them on: the engine's real and imaginary
//! parts and trigonometric periods.
#[allow(unused_imports)]
use bela_sets::prelude::*;

use bela_core::{Expr, Func, Special};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::operation_ref::OperationRef;

fn as_real_imag(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    static PARTS: OperationRef = OperationRef::new("Expr.as_real_imag");
    (PARTS.kernel)(ctx, args)
}
use crate::value::Value;

macro_rules! fn_as_real_imag {
    ($stat:ident, $module:literal, $cls:literal) => {
        pub static $stat: Op = Op::method(
            concat!($cls, ".as_real_imag"),
            concat!("sympy.functions.", $module, ".", $cls, ".as_real_imag"),
            $cls,
            &[
                pos("self", Ty::Basic),
                opt("deep", Ty::Truthy, Lit::Bool(true)),
                varkw("hints"),
            ],
            Ty::Any,
            as_real_imag,
        );
    };
}

fn_as_real_imag!(AS_REAL_IMAG_RE, "elementary.complexes", "re");
fn_as_real_imag!(AS_REAL_IMAG_IM, "elementary.complexes", "im");
fn_as_real_imag!(AS_REAL_IMAG_EXP, "elementary.exponential", "exp");
fn_as_real_imag!(AS_REAL_IMAG_LOG, "elementary.exponential", "log");
fn_as_real_imag!(AS_REAL_IMAG_SINH, "elementary.hyperbolic", "sinh");
fn_as_real_imag!(AS_REAL_IMAG_COSH, "elementary.hyperbolic", "cosh");
fn_as_real_imag!(AS_REAL_IMAG_TANH, "elementary.hyperbolic", "tanh");
fn_as_real_imag!(AS_REAL_IMAG_COTH, "elementary.hyperbolic", "coth");
fn_as_real_imag!(
    AS_REAL_IMAG_RECIPROCAL_HYPERBOLIC,
    "elementary.hyperbolic",
    "ReciprocalHyperbolicFunction"
);
fn_as_real_imag!(AS_REAL_IMAG_SIN, "elementary.trigonometric", "sin");
fn_as_real_imag!(AS_REAL_IMAG_COS, "elementary.trigonometric", "cos");
fn_as_real_imag!(AS_REAL_IMAG_TAN, "elementary.trigonometric", "tan");
fn_as_real_imag!(AS_REAL_IMAG_COT, "elementary.trigonometric", "cot");
fn_as_real_imag!(
    AS_REAL_IMAG_RECIPROCAL_TRIGONOMETRIC,
    "elementary.trigonometric",
    "ReciprocalTrigonometricFunction"
);
fn_as_real_imag!(AS_REAL_IMAG_AIRYBASE, "special.bessel", "AiryBase");

/// `Ynm.as_real_imag(self, deep=True, **hints)`: the harmonic's defining
/// formula split by `exp(I*m*phi)`, the normalisation times
/// `assoc_legendre(n, m, cos(theta))` times `cos(m*phi)` and `sin(m*phi)`
/// (SymPy reads neither `deep` nor the hints).
pub static AS_REAL_IMAG_YNM: Op = Op::method(
    "Ynm.as_real_imag",
    "sympy.functions.special.spherical_harmonics.Ynm.as_real_imag",
    "Ynm",
    &[
        pos("self", Ty::Basic),
        opt("deep", Ty::Truthy, Lit::Bool(true)),
        varkw("hints"),
    ],
    Ty::Any,
    ynm_as_real_imag,
);

fn ynm_as_real_imag(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let [n, m, theta, phi] = e.args() else {
        return as_real_imag(ctx, a);
    };
    let c = ctx.core;
    let (re, im) = ctx.detached(|| -> bela_core::Result<(Expr, Expr)> {
        let odd = c.add([c.mul([c.integer(2), n.clone()])?, c.integer(1)])?;
        let area = c.mul([c.integer(4), c.special(Special::Pi)])?;
        let above = c.func(Func::Factorial, &[c.sub(n, m)?])?;
        let below = c.func(Func::Factorial, &[c.add([n.clone(), m.clone()])?])?;
        let norm = c.sqrt(&c.div(&c.mul([c.div(&odd, &area)?, above])?, &below)?)?;
        let legendre = c.func(
            Func::AssocLegendre,
            &[
                n.clone(),
                m.clone(),
                c.func(Func::Cos, std::slice::from_ref(theta))?,
            ],
        )?;
        let turn = c.mul([m.clone(), phi.clone()])?;
        Ok((
            c.mul([
                norm.clone(),
                c.func(Func::Cos, std::slice::from_ref(&turn))?,
                legendre.clone(),
            ])?,
            c.mul([norm, c.func(Func::Sin, &[turn])?, legendre])?,
        ))
    })?;
    Ok(Value::Tuple(vec![Value::Expr(re), Value::Expr(im)]))
}

macro_rules! fn_period {
    ($stat:ident, $cls:literal) => {
        pub static $stat: Op = Op::method(
            concat!($cls, ".period"),
            concat!("sympy.functions.elementary.trigonometric.", $cls, ".period"),
            $cls,
            &[pos("self", Ty::Basic), opt("symbol", Ty::Any, Lit::None)],
            Ty::Expr,
            period,
        );
    };
}

/// The period of a trigonometric function of a linear argument in
/// `symbol` (the argument's own symbol when omitted).
fn period(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.basic(ctx, 0)?;
    let symbol = match a.value(1) {
        v if v.is_none() => None,
        v => Some(ctx.sympify_expr(&v)?),
    };
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| {
        c.trig_function_period(&f, symbol.as_ref())
    })?))
}

fn_period!(PERIOD_SIN, "sin");
fn_period!(PERIOD_COS, "cos");
fn_period!(PERIOD_TAN, "tan");
fn_period!(PERIOD_COT, "cot");
fn_period!(PERIOD_SEC, "sec");
fn_period!(PERIOD_CSC, "csc");
