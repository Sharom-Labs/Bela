//! Individual assumption refinement and query helpers.
use crate::{
    Value,
    bind::Args,
    context::Ctx,
    error::Result,
    op::{Op, Ty, pos},
};
#[allow(unused_imports)]
use bela_assumptions::prelude::*;
use bela_assumptions::refine::Refinement;
fn refine(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let kind = match a.op.name {
        "refine_abs" => Refinement::Abs,
        "refine_Pow" => Refinement::Pow,
        "refine_arg" => Refinement::Arg,
        "refine_atan2" => Refinement::Atan2,
        "refine_re" => Refinement::Re,
        "refine_im" => Refinement::Im,
        "refine_sign" => Refinement::Sign,
        "refine_matrixelement" => Refinement::MatrixElement,
        _ => unreachable!(),
    };
    let e = a.expr(c, 0)?;
    let asm = c.sympify_expr(&a.value(1))?;
    Ok(c.core
        .refine_single(kind, &e, &asm, &crate::assumptions_context::global(c)?)?
        .map_or(Value::None, Value::Expr))
}
pub static A0: Op = Op::function(
    "refine_Pow",
    "sympy.assumptions.refine.refine_Pow",
    &[pos("expr", Ty::Any), pos("assumptions", Ty::Any)],
    Ty::Any,
    refine,
);

pub static A1: Op = Op::function(
    "refine_abs",
    "sympy.assumptions.refine.refine_abs",
    &[pos("expr", Ty::Any), pos("assumptions", Ty::Any)],
    Ty::Any,
    refine,
);

pub static A2: Op = Op::function(
    "refine_arg",
    "sympy.assumptions.refine.refine_arg",
    &[pos("expr", Ty::Any), pos("assumptions", Ty::Any)],
    Ty::Any,
    refine,
);

pub static A3: Op = Op::function(
    "refine_atan2",
    "sympy.assumptions.refine.refine_atan2",
    &[pos("expr", Ty::Any), pos("assumptions", Ty::Any)],
    Ty::Any,
    refine,
);

pub static A4: Op = Op::function(
    "refine_im",
    "sympy.assumptions.refine.refine_im",
    &[pos("expr", Ty::Any), pos("assumptions", Ty::Any)],
    Ty::Any,
    refine,
);

pub static A5: Op = Op::function(
    "refine_re",
    "sympy.assumptions.refine.refine_re",
    &[pos("expr", Ty::Any), pos("assumptions", Ty::Any)],
    Ty::Any,
    refine,
);

pub static A6: Op = Op::function(
    "refine_sign",
    "sympy.assumptions.refine.refine_sign",
    &[pos("expr", Ty::Any), pos("assumptions", Ty::Any)],
    Ty::Any,
    refine,
);

pub static MATRIX_ELEMENT: Op = Op::function(
    "refine_matrixelement",
    "sympy.assumptions.refine.refine_matrixelement",
    &[pos("expr", Ty::Any), pos("assumptions", Ty::Any)],
    Ty::Any,
    refine,
);
