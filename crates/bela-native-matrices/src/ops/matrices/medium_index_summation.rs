//! Shared-table operations of `sympy.matrices.expressions.matexpr` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use bela_tensor::array_expr::from_indexed;
use bela_tensor::array_expr::to_matrix;

/// `from_index_summation(expr, first_index=None, last_index=None, dimensions=None)`
pub static MATRIXEXPR_FROM_INDEX_SUMMATION: Op = Op::method(
    "MatrixExpr.from_index_summation",
    "sympy.matrices.expressions.matexpr.MatrixExpr.from_index_summation",
    "MatrixExpr",
    &[
        pos("expr", Ty::Expr),
        opt("first_index", Ty::Any, Lit::None),
        opt("last_index", Ty::Any, Lit::None),
        opt("dimensions", Ty::Any, Lit::None),
    ],
    Ty::Any,
    matrixexpr_from_index_summation,
)
.staticmethod();

fn matrixexpr_from_index_summation(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut first = Vec::new();
    for index in [a.value(1), a.value(2)] {
        if !matches!(index, Value::None) {
            first.push(c.sympify_expr(&index)?);
        }
    }
    // SymPy accepts dimensions for compatibility but does not use it.
    let array = from_indexed::convert_indexed_to_array(&a.expr(c, 0)?, Some(first))?;
    Ok(to_matrix::convert_array_to_matrix(&array)?.map_or(Value::None, Value::Expr))
}

crate::register_ops! {
    MATRIXEXPR_FROM_INDEX_SUMMATION,
}
