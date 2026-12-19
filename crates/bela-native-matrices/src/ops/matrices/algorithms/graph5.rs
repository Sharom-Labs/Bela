//! Component decompositions, using the shared graph, extraction and block kernels.
use super::call_method;
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Lit, Ty, opt, pos},
};
use num_traits::ToPrimitive;
use bela_matrices::expressions::blockmatrix;
use bela_matrices::expressions::permutation;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

fn decomposition(c: &Ctx<'_>, a: &Args, strongly: bool) -> Result<Value> {
    let receiver = a.value(0);
    let operation = if strongly {
        &super::STRONGLY_CONNECTED_COMPONENTS
    } else {
        &super::CONNECTED_COMPONENTS
    };
    let groups = call_method(c, operation, receiver.clone(), vec![], vec![])?;
    let mut groups = crate::context::readers::list(c, &groups)?;
    if strongly && !a.truthy(c, 1)? {
        groups.reverse();
    }
    let mut indices = Vec::new();
    for group in &groups {
        for index in crate::context::readers::list(c, group)? {
            indices.push(c.host.int(&index)?.to_big().to_i64().ok_or_else(|| {
                bela_core::Error::InvalidArgument("Permutation index is too large".into())
            })?);
        }
    }
    // Preserve the public Permutation constructor's validation of overridden
    // component sequences (duplicates, holes and negative indices).
    let indices = bela_combinatorics::perm::forms::from_array(&indices, None)
        .map_err(|e| bela_core::Error::InvalidArgument(e.message))?;
    let p = permutation::permutation_node(c.core, &indices)?;
    let p = permutation::new(c.core, &p)?;
    let mut rows = Vec::new();
    for row in &groups {
        let mut blocks = Vec::new();
        let columns: &[Value] = if strongly {
            &groups
        } else {
            std::slice::from_ref(row)
        };
        for column in columns {
            let block = if !c.host.matrix_native_getitem(&receiver) {
                c.host.call_method(
                    &receiver,
                    "__getitem__",
                    vec![Value::Tuple(vec![row.clone(), column.clone()])],
                    vec![],
                )?
            } else {
                call_method(
                    c,
                    &super::EXTRACT,
                    receiver.clone(),
                    vec![row.clone(), column.clone()],
                    vec![],
                )?
            };
            blocks.push(c.sympify_expr(&block)?);
        }
        rows.push(blocks);
    }
    let blocks = if strongly {
        blockmatrix::new(c.core, rows)?
    } else {
        blockmatrix::diag(c.core, rows.into_iter().flatten().collect())?
    };
    Ok(Value::Tuple(vec![Value::Expr(p), Value::Expr(blocks)]))
}

pub static CONNECTED_DECOMPOSITION: Op = Op::method(
    "MatrixBase.connected_components_decomposition",
    "sympy.matrices.matrixbase.MatrixBase.connected_components_decomposition",
    "MatrixBase",
    &[pos("self", Ty::Matrix)],
    Ty::Any,
    |c, a| decomposition(c, a, false),
)
.borrow_objects();
pub static STRONGLY_CONNECTED_DECOMPOSITION: Op = Op::method(
    "MatrixBase.strongly_connected_components_decomposition",
    "sympy.matrices.matrixbase.MatrixBase.strongly_connected_components_decomposition",
    "MatrixBase",
    &[
        pos("self", Ty::Matrix),
        opt("lower", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| decomposition(c, a, true),
)
.borrow_objects();

/// Portable construction of the scalar entry receiver without a Python parser.
pub static MATRIX_ELEMENT_VALUE: Op = Op::function(
    "_matrix_element",
    "sympy_bela._runtime.matrix_element",
    &[pos("parent", Ty::Any), pos("i", Ty::Any), pos("j", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Expr(bela_matrices::expressions::matexpr::element(
            c.core,
            &a.expr(c, 0)?,
            &a.expr(c, 1)?,
            &a.expr(c, 2)?,
        )?))
    },
);
