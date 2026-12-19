//! Scalar special functions whose native names keep their textbook notation.
use bela_core::Func;

use crate::op::{Ty, pos};
use crate::{Op, Value};

macro_rules! unary {
    ($($id:ident, $func:ident, $name:literal, $doc:literal;)*) => {$(
        pub static $id: Op = Op::function(
            concat!("native.", $name),
            concat!("sympy_bela.special.", $name),
            &[pos("x", Ty::Basic)],
            Ty::Basic,
            |c, a| Ok(Value::Expr(c.core.func(Func::$func, &[a.expr(c, 0)?])?)),
        )
        .native_construction()
        .source_documentation(Some($doc));
    )*};
}

unary! {
    ERF, Erf, "erf", "The error function, 2/sqrt(pi) times the integral of exp(-t**2) from 0 to x.";
    EI, Ei, "Ei", "The exponential integral Ei(x), with the real principal value on the real axis.";
    SI, Si, "Si", "The sine integral, the integral of sin(t)/t from 0 to x.";
    CI, Ci, "Ci", "The cosine integral Ci(x), with its principal logarithmic branch.";
    LI, LogIntegral, "li", "The logarithmic integral li(x), with principal value across t=1 on the positive real axis.";
}

crate::register_ops! { ERF, EI, SI, CI, LI }
