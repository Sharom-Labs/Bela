//! `f(x).inverse(argindex=1)`: the class of the function's inverse
//! (`asin` for `sin`), as SymPy returns it: the class, not an application.

use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

macro_rules! fn_inverse {
    ($stat:ident, $module:literal, $cls:literal, $inverse:literal) => {
        fn_inverse!(
            $stat,
            $module,
            $cls,
            $inverse,
            &[
                pos("self", Ty::Basic),
                opt("argindex", Ty::Any, Lit::Int(1))
            ]
        );
    };
    ($stat:ident, $module:literal, $cls:literal, $inverse:literal, $params:expr) => {
        pub static $stat: Op = Op::method(
            concat!($cls, ".inverse"),
            concat!("sympy.functions.", $module, ".", $cls, ".inverse"),
            $cls,
            $params,
            Ty::Any,
            |_, _| Ok(Value::Class($inverse.into())),
        );
    };
}

fn_inverse!(
    INVERSE_CONJUGATE,
    "elementary.complexes",
    "conjugate",
    "conjugate",
    &[pos("self", Ty::Basic)]
);
fn_inverse!(INVERSE_EXPBASE, "elementary.exponential", "ExpBase", "log");
fn_inverse!(INVERSE_LOG, "elementary.exponential", "log", "exp");
fn_inverse!(INVERSE_SINH, "elementary.hyperbolic", "sinh", "asinh");
fn_inverse!(INVERSE_TANH, "elementary.hyperbolic", "tanh", "atanh");
fn_inverse!(INVERSE_COTH, "elementary.hyperbolic", "coth", "acoth");
fn_inverse!(INVERSE_ASINH, "elementary.hyperbolic", "asinh", "sinh");
fn_inverse!(INVERSE_ACOSH, "elementary.hyperbolic", "acosh", "cosh");
fn_inverse!(INVERSE_ATANH, "elementary.hyperbolic", "atanh", "tanh");
fn_inverse!(INVERSE_ACOTH, "elementary.hyperbolic", "acoth", "coth");
fn_inverse!(INVERSE_ASECH, "elementary.hyperbolic", "asech", "sech");
fn_inverse!(INVERSE_ACSCH, "elementary.hyperbolic", "acsch", "csch");
fn_inverse!(INVERSE_TAN, "elementary.trigonometric", "tan", "atan");
fn_inverse!(INVERSE_COT, "elementary.trigonometric", "cot", "acot");
fn_inverse!(INVERSE_ASIN, "elementary.trigonometric", "asin", "sin");
fn_inverse!(INVERSE_ACOS, "elementary.trigonometric", "acos", "cos");
fn_inverse!(INVERSE_ATAN, "elementary.trigonometric", "atan", "tan");
fn_inverse!(INVERSE_ACOT, "elementary.trigonometric", "acot", "cot");
fn_inverse!(INVERSE_ASEC, "elementary.trigonometric", "asec", "sec");
fn_inverse!(INVERSE_ACSC, "elementary.trigonometric", "acsc", "csc");
fn_inverse!(INVERSE_ERF, "special.error_functions", "erf", "erfinv");
fn_inverse!(INVERSE_ERFC, "special.error_functions", "erfc", "erfcinv");
fn_inverse!(INVERSE_ERFINV, "special.error_functions", "erfinv", "erf");
fn_inverse!(
    INVERSE_ERFCINV,
    "special.error_functions",
    "erfcinv",
    "erfc"
);
