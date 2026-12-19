//! Native fractional part makes the rounding convention explicit.
use bela_core::Func;

use crate::convention::{Choice, Convention, choice};
use crate::op::{Ty, kwonly_required, pos};
use crate::{Op, Value};

pub static ROUNDING: Convention = Convention {
    keyword: "rounding",
    choices: &[
        Choice {
            canonical: "floor",
            synonyms: &[],
            meaning: "round toward negative infinity",
        },
        Choice {
            canonical: "truncate",
            synonyms: &[],
            meaning: "round toward zero",
        },
    ],
};

pub static FRACTIONAL_PART: Op = Op::function(
    "native.fractional_part",
    "sympy_bela.ext.native.fractional_part",
    &[pos("x", Ty::Basic), kwonly_required("rounding", Ty::Any)],
    Ty::Basic,
    |c, a| {
        let f = match choice(c, a, 1)?.canonical {
            "floor" => Func::Frac,
            _ => Func::TruncatedFrac,
        };
        Ok(Value::Expr(c.core.func(f, &[a.expr(c, 0)?])?))
    },
)
.native_construction()
.conventions(&[&ROUNDING])
.missing_argument_hint("pass rounding=\"floor\" or rounding=\"truncate\"")
.positional_overflow_hint("pass rounding=\"floor\" or rounding=\"truncate\" by keyword")
.source_documentation(Some(
    "For real x, rounding=\"floor\" returns x - floor(x) and rounding=\"truncate\" returns \
     x - trunc(x). At x=-5/4 they return 3/4 and -1/4 respectively. Floor also applies \
     componentwise to complex x. The spelling of rounding is case-insensitive.",
));

crate::register_ops! { FRACTIONAL_PART }
