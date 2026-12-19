//! Native special functions named after Greek letters. Their long names
//! leave `gamma`, `beta` and `zeta` available to user symbols.
use bela_core::Func;

use crate::op::{Lit, Ty, kwonly, pos};
use crate::{Op, Value};

pub static GAMMA_FUNCTION: Op = Op::function(
    "native.gamma_function",
    "sympy_bela.special.gamma_function",
    &[pos("x", Ty::Expr)],
    Ty::Expr,
    |c, a| Ok(Value::Expr(c.core.func(Func::Gamma, &[a.expr(c, 0)?])?)),
)
.native_construction()
.source_documentation(Some("The gamma function."));

pub static BETA_FUNCTION: Op = Op::function(
    "native.beta_function",
    "sympy_bela.special.beta_function",
    &[pos("a", Ty::Expr), pos("b", Ty::Expr)],
    Ty::Expr,
    |c, a| {
        Ok(Value::Expr(
            c.core.func(Func::Beta, &[a.expr(c, 0)?, a.expr(c, 1)?])?,
        ))
    },
)
.native_construction()
.source_documentation(Some("The beta function."));

pub static ZETA_FUNCTION: Op = Op::function(
    "native.zeta_function",
    "sympy_bela.special.zeta_function",
    &[pos("s", Ty::Expr), kwonly("a", Ty::Any, Lit::None)],
    Ty::Expr,
    |c, a| {
        let mut args = vec![a.expr(c, 0)?];
        if !matches!(a.value(1), Value::None) {
            args.push(a.expr(c, 1)?);
        }
        Ok(Value::Expr(c.core.func(Func::Zeta, &args)?))
    },
)
.native_construction()
.source_documentation(Some("The Riemann or Hurwitz zeta function."));

crate::register_ops! { GAMMA_FUNCTION, BETA_FUNCTION, ZETA_FUNCTION }
