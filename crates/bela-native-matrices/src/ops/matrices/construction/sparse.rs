//! `SparseRepMatrix`'s own methods (`sympy.matrices.sparse`): the
//! decompositions and triangular solves that follow the nonzero
//! structure, and the structural queries.
use bela_matrix::prelude::SparseContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use super::{ints, recv, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

const SELF: crate::op::Param = pos("self", Ty::Matrix);
const HERMITIAN: crate::op::Param = opt("hermitian", Ty::Truthy, Lit::Bool(true));

macro_rules! sparse_method {
    ($stat:ident, $name:literal, $params:expr, $ret:expr, $kernel:ident) => {
        pub static $stat: Op = Op::method(
            concat!("SparseRepMatrix.", $name),
            concat!("sympy.matrices.sparse.SparseRepMatrix.", $name),
            "SparseRepMatrix",
            $params,
            $ret,
            $kernel,
        );
    };
}

sparse_method!(
    SPARSE_CHOLESKY,
    "cholesky",
    &[SELF, HERMITIAN],
    Ty::Matrix,
    cholesky
);
sparse_method!(
    SPARSE_LDL_DECOMPOSITION,
    "LDLdecomposition",
    &[SELF, HERMITIAN],
    Ty::Any,
    ldl_decomposition
);
sparse_method!(
    SPARSE_LOWER_TRIANGULAR_SOLVE,
    "lower_triangular_solve",
    &[SELF, pos("rhs", Ty::Matrix)],
    Ty::Matrix,
    lower_triangular_solve
);
sparse_method!(
    SPARSE_UPPER_TRIANGULAR_SOLVE,
    "upper_triangular_solve",
    &[SELF, pos("rhs", Ty::Matrix)],
    Ty::Matrix,
    upper_triangular_solve
);
sparse_method!(SPARSE_LIUPC, "liupc", &[SELF], Ty::Any, liupc);
sparse_method!(
    SPARSE_ROW_STRUCTURE_SYMBOLIC_CHOLESKY,
    "row_structure_symbolic_cholesky",
    &[SELF],
    Ty::Any,
    row_structure_symbolic_cholesky
);

fn cholesky(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let hermitian = a.truthy(ctx, 1)?;
    Ok(same(ctx.core.matrix_cholesky_sparse(&m, hermitian)?))
}

fn ldl_decomposition(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let hermitian = a.truthy(ctx, 1)?;
    let (l, d) = ctx.core.matrix_ldl_sparse(&m, hermitian)?;
    Ok(Value::Tuple(vec![same(l), same(d)]))
}

fn triangular(ctx: &Ctx<'_>, a: &Args, upper: bool) -> Result<Value> {
    let m = recv(ctx, a)?;
    let rhs = ctx.host.matrix(&a.value(1))?;
    let core = ctx.core;
    let r = ctx.detached(|| core.matrix_triangular_solve_sparse(&m, &rhs, upper))?;
    Ok(same(r))
}

fn lower_triangular_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    triangular(ctx, a, false)
}

fn upper_triangular_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    triangular(ctx, a, true)
}

fn lists(rows: Vec<Vec<usize>>) -> Value {
    Value::List(rows.into_iter().map(|r| Value::List(ints(r))).collect())
}

/// `M.liupc()`: `(R, parent)`.
fn liupc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let (r, parent) = ctx.core.matrix_liupc(&m);
    Ok(Value::Tuple(vec![lists(r), Value::List(ints(parent))]))
}

fn row_structure_symbolic_cholesky(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(lists(ctx.core.matrix_row_structure(&m)))
}
