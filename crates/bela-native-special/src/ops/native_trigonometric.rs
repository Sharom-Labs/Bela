//! Native circular functions and their inverses. The inverses use the
//! `arc` names of mathematical notation and NumPy (`arcsin`, not SymPy's
//! `asin`); `arctan2` takes keyword-only `x=` and `y=` because Python and C
//! order them (y, x) while Excel and Mathematica order them (x, y) (native
//! API design, "Functions sweep").
use bela_core::Func;

use crate::op::{Ty, kwonly_required, pos};
use crate::{Op, Value};

macro_rules! unary {
    ($($name:ident = $f:ident, $text:literal, $doc:literal;)*) => {$(
        pub static $name: Op = Op::function(
            concat!("native.", $text),
            concat!("sympy_bela.ext.native.", $text),
            &[pos("x", Ty::Basic)],
            Ty::Basic,
            |c, a| Ok(Value::Expr(c.core.func(Func::$f, &[a.expr(c, 0)?])?)),
        )
        .native_construction()
        .source_documentation(Some($doc));
    )*};
}
pub(crate) use unary;

unary! {
    SIN = Sin, "sin", "The sine (argument in radians).";
    COS = Cos, "cos", "The cosine (argument in radians).";
    TAN = Tan, "tan", "The tangent (argument in radians).";
    COT = Cot, "cot", "The cotangent (argument in radians).";
    SEC = Sec, "sec", "The secant (argument in radians).";
    CSC = Csc, "csc", "The cosecant (argument in radians).";
    ARCSIN = Asin, "arcsin", "The inverse sine (principal branch).";
    ARCCOS = Acos, "arccos", "The inverse cosine (principal branch).";
    ARCTAN = Atan, "arctan", "The inverse tangent (principal branch). For the angle of a point use arctan2(x=, y=).";
    ARCCOT = Acot, "arccot", "The inverse cotangent (principal branch).";
    ARCSEC = Asec, "arcsec", "The inverse secant (principal branch).";
    ARCCSC = Acsc, "arccsc", "The inverse cosecant (principal branch).";
}

pub static ARCTAN2: Op = Op::function(
    "native.arctan2",
    "sympy_bela.ext.native.arctan2",
    &[
        kwonly_required("x", Ty::Basic),
        kwonly_required("y", Ty::Basic),
    ],
    Ty::Basic,
    |c, a| {
        let (x, y) = (a.expr(c, 0)?, a.expr(c, 1)?);
        Ok(Value::Expr(c.core.func(Func::Atan2, &[y, x])?))
    },
)
.native_construction()
.missing_argument_hint("pass both coordinates by keyword: arctan2(x=..., y=...)")
.positional_overflow_hint(
    "arctan2(x=..., y=...); the order of positional coordinates differs between conventions",
)
.source_documentation(Some(
    "The angle of the point (x, y) from the positive x axis, in (-pi, pi]. Both \
     coordinates are keyword-only: arctan2(x=..., y=...).",
));

crate::register_ops! {
    SIN, COS, TAN, COT, SEC, CSC, ARCSIN, ARCCOS, ARCTAN, ARCCOT, ARCSEC, ARCCSC, ARCTAN2
}
