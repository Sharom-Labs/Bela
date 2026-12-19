//! `eval` of the `sympy.functions.elementary` classes.

use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::functions::eval::fn_eval;

fn_eval!(EVAL_RE, "elementary.complexes", "re", [pos("arg", Ty::Any)]);
fn_eval!(EVAL_IM, "elementary.complexes", "im", [pos("arg", Ty::Any)]);
fn_eval!(
    EVAL_SIGN,
    "elementary.complexes",
    "sign",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ABS,
    "elementary.complexes",
    "Abs",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ARG,
    "elementary.complexes",
    "arg",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_CONJUGATE,
    "elementary.complexes",
    "conjugate",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_TRANSPOSE,
    "elementary.complexes",
    "transpose",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ADJOINT,
    "elementary.complexes",
    "adjoint",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_POLAR_LIFT,
    "elementary.complexes",
    "polar_lift",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_PERIODIC_ARGUMENT,
    "elementary.complexes",
    "periodic_argument",
    [pos("ar", Ty::Any), pos("period", Ty::Any)]
);
fn_eval!(
    EVAL_PRINCIPAL_BRANCH,
    "elementary.complexes",
    "principal_branch",
    [pos("x", Ty::Any), pos("period", Ty::Any)]
);
fn_eval!(
    EVAL_EXP,
    "elementary.exponential",
    "exp",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_LOG,
    "elementary.exponential",
    "log",
    [pos("arg", Ty::Any), opt("base", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_LAMBERTW,
    "elementary.exponential",
    "LambertW",
    [pos("x", Ty::Any), opt("k", Ty::Any, Lit::None)]
);
fn_eval!(
    EVAL_SINH,
    "elementary.hyperbolic",
    "sinh",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_COSH,
    "elementary.hyperbolic",
    "cosh",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_TANH,
    "elementary.hyperbolic",
    "tanh",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_COTH,
    "elementary.hyperbolic",
    "coth",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_RECIPROCALHYPERBOLICFUNCTION,
    "elementary.hyperbolic",
    "ReciprocalHyperbolicFunction",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ASINH,
    "elementary.hyperbolic",
    "asinh",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ACOSH,
    "elementary.hyperbolic",
    "acosh",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ATANH,
    "elementary.hyperbolic",
    "atanh",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ACOTH,
    "elementary.hyperbolic",
    "acoth",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ASECH,
    "elementary.hyperbolic",
    "asech",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ACSCH,
    "elementary.hyperbolic",
    "acsch",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ROUNDFUNCTION,
    "elementary.integers",
    "RoundFunction",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_FRAC,
    "elementary.integers",
    "frac",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_REM,
    "elementary.miscellaneous",
    "Rem",
    [pos("p", Ty::Any), pos("q", Ty::Any)]
);
fn_eval!(
    EVAL_SIN,
    "elementary.trigonometric",
    "sin",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_COS,
    "elementary.trigonometric",
    "cos",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_TAN,
    "elementary.trigonometric",
    "tan",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_COT,
    "elementary.trigonometric",
    "cot",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_RECIPROCALTRIGONOMETRICFUNCTION,
    "elementary.trigonometric",
    "ReciprocalTrigonometricFunction",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_SINC,
    "elementary.trigonometric",
    "sinc",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ASIN,
    "elementary.trigonometric",
    "asin",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ACOS,
    "elementary.trigonometric",
    "acos",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ATAN,
    "elementary.trigonometric",
    "atan",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ACOT,
    "elementary.trigonometric",
    "acot",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ASEC,
    "elementary.trigonometric",
    "asec",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ACSC,
    "elementary.trigonometric",
    "acsc",
    [pos("arg", Ty::Any)]
);
fn_eval!(
    EVAL_ATAN2,
    "elementary.trigonometric",
    "atan2",
    [pos("y", Ty::Any), pos("x", Ty::Any)]
);
