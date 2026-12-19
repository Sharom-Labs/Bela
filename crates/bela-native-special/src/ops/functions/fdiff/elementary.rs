//! `fdiff` of the `sympy.functions.elementary` classes.

use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::functions::fdiff::{Indices, fn_fdiff};

fn_fdiff!(
    FDIFF_ABS,
    "elementary.complexes",
    "Abs",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_EXP,
    "elementary.exponential",
    "exp",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_LOG,
    "elementary.exponential",
    "log",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_LAMBERTW,
    "elementary.exponential",
    "LambertW",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[2])
);
fn_fdiff!(
    FDIFF_SINH,
    "elementary.hyperbolic",
    "sinh",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_COSH,
    "elementary.hyperbolic",
    "cosh",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_TANH,
    "elementary.hyperbolic",
    "tanh",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_COTH,
    "elementary.hyperbolic",
    "coth",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_CSCH,
    "elementary.hyperbolic",
    "csch",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_SECH,
    "elementary.hyperbolic",
    "sech",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ASINH,
    "elementary.hyperbolic",
    "asinh",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ACOSH,
    "elementary.hyperbolic",
    "acosh",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ATANH,
    "elementary.hyperbolic",
    "atanh",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ACOTH,
    "elementary.hyperbolic",
    "acoth",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ASECH,
    "elementary.hyperbolic",
    "asech",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ACSCH,
    "elementary.hyperbolic",
    "acsch",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_MAX,
    "elementary.miscellaneous",
    "Max",
    pos("argindex", Ty::Any),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_MIN,
    "elementary.miscellaneous",
    "Min",
    pos("argindex", Ty::Any),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_SIN,
    "elementary.trigonometric",
    "sin",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_COS,
    "elementary.trigonometric",
    "cos",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_TAN,
    "elementary.trigonometric",
    "tan",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_COT,
    "elementary.trigonometric",
    "cot",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_SEC,
    "elementary.trigonometric",
    "sec",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_CSC,
    "elementary.trigonometric",
    "csc",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_SINC,
    "elementary.trigonometric",
    "sinc",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ASIN,
    "elementary.trigonometric",
    "asin",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ACOS,
    "elementary.trigonometric",
    "acos",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ATAN,
    "elementary.trigonometric",
    "atan",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ACOT,
    "elementary.trigonometric",
    "acot",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ASEC,
    "elementary.trigonometric",
    "asec",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ACSC,
    "elementary.trigonometric",
    "acsc",
    opt("argindex", Ty::Any, Lit::Int(1)),
    Indices::Except(&[])
);
fn_fdiff!(
    FDIFF_ATAN2,
    "elementary.trigonometric",
    "atan2",
    pos("argindex", Ty::Any),
    Indices::Except(&[])
);
