//! Standalone (non-recursive) matrix refinement handlers.
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use bela_assumptions::prelude::*;
use bela_assumptions::refine::Refinement;

fn run(c: &Ctx<'_>, a: &Args, kind: Refinement) -> Result<Value> {
    let expr = a.expr(c, 0)?;
    let assumptions = c.sympify_expr(&a.value(1))?;
    let global = crate::assumptions_context::global(c)?;
    Ok(c.core
        .refine_single(kind, &expr, &assumptions, &global)?
        .map_or(Value::None, Value::Expr))
}
macro_rules! helper {
    ($op:ident, $module:literal, $name:literal, $kind:ident) => {
        pub static $op: Op = Op::function(
            $name,
            concat!("sympy.matrices.expressions.", $module, ".", $name),
            &[pos("expr", Ty::Basic), pos("assumptions", Ty::Any)],
            Ty::Any,
            |c, a| run(c, a, Refinement::$kind),
        );
    };
}
helper!(
    DETERMINANT,
    "determinant",
    "refine_Determinant",
    Determinant
);
helper!(INVERSE, "inverse", "refine_Inverse", Inverse);
helper!(TRANSPOSE, "transpose", "refine_Transpose", Transpose);
helper!(MATMUL, "matmul", "refine_MatMul", MatMul);
