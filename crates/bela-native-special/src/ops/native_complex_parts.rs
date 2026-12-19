//! Native `phase(x)`, the principal argument of a complex number in
//! (-pi, pi]. Named after Python's `cmath.phase`: "argument" also means a
//! function input (native API design, "Functions sweep"). The absolute
//! value is Python's `abs(x)`.
use super::native_trigonometric::unary;
use bela_core::Func;

use crate::op::{Ty, pos, posonly};
use crate::{Op, Value};

unary! {
    PHASE = Arg, "phase", "The principal argument (phase angle) of a complex number, in (-pi, pi].";
}

pub static REAL_PART: Op = Op::function(
    "native.real_part",
    "sympy_bela.Expression.real_part",
    &[posonly("expression", Ty::Expr)],
    Ty::Expr,
    |c, a| Ok(Value::Expr(c.core.func(Func::Re, &[a.expr(c, 0)?])?)),
)
.source_documentation(Some("The real part of the expression."));

pub static IMAGINARY_PART: Op = Op::function(
    "native.imaginary_part",
    "sympy_bela.Expression.imaginary_part",
    &[posonly("expression", Ty::Expr)],
    Ty::Expr,
    |c, a| Ok(Value::Expr(c.core.func(Func::Im, &[a.expr(c, 0)?])?)),
)
.source_documentation(Some("The imaginary part of the expression."));

crate::register_ops! { PHASE, REAL_PART, IMAGINARY_PART }
