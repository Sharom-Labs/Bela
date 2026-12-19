//! Decompositions (Cholesky, LDL, fraction-free LU, QR, Householder) and
//! the solves built on them.
use bela_matrix::prelude::DecomposeContext as _;
use bela_matrix::prelude::HouseholderContext as _;
use bela_matrix::prelude::SolveContext as _;
use bela_matrix::prelude::SparseContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use bela_core::Error;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;

use super::{ints, matrix_method, of, recv, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Ty, opt, pos};
use crate::{MatrixClass, Value};

const SELF: crate::op::Param = pos("self", Ty::Matrix);
const HERMITIAN: crate::op::Param = opt("hermitian", Ty::Truthy, Lit::Bool(true));
const UPPER: crate::op::Param = opt("upper", Ty::Any, Lit::Bool(true));

matrix_method!(
    CHOLESKY,
    "cholesky",
    &[SELF, HERMITIAN],
    Ty::Matrix,
    cholesky
);
matrix_method!(
    LDL_DECOMPOSITION,
    "LDLdecomposition",
    &[SELF, HERMITIAN],
    Ty::Any,
    ldl_decomposition
);
matrix_method!(
    LU_DECOMPOSITION_FF,
    "LUdecompositionFF",
    &[SELF],
    Ty::Any,
    lu_decomposition_ff
);
matrix_method!(
    QR_DECOMPOSITION,
    "QRdecomposition",
    &[SELF],
    Ty::Any,
    qr_decomposition
);
matrix_method!(
    BIDIAGONALIZE,
    "bidiagonalize",
    &[SELF, UPPER],
    Ty::Matrix,
    bidiagonalize
);
matrix_method!(
    BIDIAGONAL_DECOMPOSITION,
    "bidiagonal_decomposition",
    &[SELF, UPPER],
    Ty::Any,
    bidiagonal_decomposition
);
matrix_method!(
    UPPER_HESSENBERG_DECOMPOSITION,
    "upper_hessenberg_decomposition",
    &[SELF],
    Ty::Any,
    upper_hessenberg_decomposition
);
matrix_method!(
    GAUSS_JORDAN_SOLVE,
    "gauss_jordan_solve",
    &[
        SELF,
        pos("B", Ty::Matrix),
        opt("freevar", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    gauss_jordan_solve
);
matrix_method!(
    LOWER_TRIANGULAR_SOLVE,
    "lower_triangular_solve",
    &[SELF, pos("rhs", Ty::Matrix)],
    Ty::Matrix,
    lower_triangular_solve
);
matrix_method!(
    UPPER_TRIANGULAR_SOLVE,
    "upper_triangular_solve",
    &[SELF, pos("rhs", Ty::Matrix)],
    Ty::Matrix,
    upper_triangular_solve
);
matrix_method!(
    DIAGONAL_SOLVE,
    "diagonal_solve",
    &[SELF, pos("rhs", Ty::Matrix)],
    Ty::Matrix,
    diagonal_solve
);
matrix_method!(
    CHOLESKY_SOLVE,
    "cholesky_solve",
    &[SELF, pos("rhs", Ty::Matrix)],
    Ty::Matrix,
    cholesky_solve
);
matrix_method!(
    LDL_SOLVE,
    "LDLsolve",
    &[SELF, pos("rhs", Ty::Matrix)],
    Ty::Matrix,
    ldl_solve
);
matrix_method!(
    QR_SOLVE,
    "QRsolve",
    &[SELF, pos("b", Ty::Matrix)],
    Ty::Matrix,
    qr_solve
);

/// The dense class's own versions (`sympy.matrices.dense.DenseMatrix`).
macro_rules! dense_method {
    ($stat:ident, $name:literal, $params:expr, $ret:expr, $kernel:ident) => {
        pub static $stat: crate::op::Op = crate::op::Op::method(
            concat!("DenseMatrix.", $name),
            concat!("sympy.matrices.dense.DenseMatrix.", $name),
            "DenseMatrix",
            $params,
            $ret,
            $kernel,
        );
    };
}

dense_method!(
    DENSE_CHOLESKY,
    "cholesky",
    &[SELF, HERMITIAN],
    Ty::Matrix,
    cholesky
);
dense_method!(
    DENSE_LDL_DECOMPOSITION,
    "LDLdecomposition",
    &[SELF, HERMITIAN],
    Ty::Any,
    ldl_decomposition
);
dense_method!(
    DENSE_LOWER_TRIANGULAR_SOLVE,
    "lower_triangular_solve",
    &[SELF, pos("rhs", Ty::Matrix)],
    Ty::Matrix,
    lower_triangular_solve
);
dense_method!(
    DENSE_UPPER_TRIANGULAR_SOLVE,
    "upper_triangular_solve",
    &[SELF, pos("rhs", Ty::Matrix)],
    Ty::Matrix,
    upper_triangular_solve
);

fn cholesky(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let hermitian = a.truthy(ctx, 1)?;
    Ok(same(ctx.core.matrix_cholesky_checked(&m, hermitian)?))
}

fn ldl_decomposition(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let hermitian = a.truthy(ctx, 1)?;
    let (l, d) = ctx.core.matrix_ldl_checked(&m, hermitian)?;
    Ok(Value::Tuple(vec![same(l), same(d)]))
}

/// `M.LUdecompositionFF()`: `P, L, D` sparse, `U` of the receiver's
/// mutable class.
fn lu_decomposition_ff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let (p, l, d, u) = ctx.core.matrix_lu_ff(&m)?;
    let sparse = |m| of(m, MatrixClass::MutableSparse);
    Ok(Value::Tuple(vec![
        sparse(p),
        sparse(l),
        sparse(d),
        of(u, MatrixClass::ReceiverMutable),
    ]))
}

/// `M.QRdecomposition()`.
fn qr_decomposition(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let m = ctx.host.matrix(&receiver)?;
    let mutable_class = if ctx.host.matrix_is_sparse(&receiver) {
        "MutableSparseMatrix"
    } else {
        "MutableDenseMatrix"
    };
    let core = ctx.core;
    let (q, r) = ctx.detached(|| core.matrix_qr_named(&m, true, mutable_class))?;
    Ok(Value::Tuple(vec![same(q), same(r)]))
}

/// `upper` must be a `bool` (SymPy checks `isinstance(upper, bool)`).
fn upper(a: &Args) -> Result<bool> {
    match a.value(1) {
        Value::Bool(b) => Ok(b),
        _ => Err(NativeError::Core(Error::InvalidArgument(
            "upper must be a boolean".into(),
        ))),
    }
}

fn bidiagonalize(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let upper = upper(a)?;
    let b = ctx.core.matrix_bidiagonalize(&m, upper)?;
    Ok(of(b, MatrixClass::ReceiverMutable))
}

fn bidiagonal_decomposition(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let upper = upper(a)?;
    let (u, b, v) = ctx.core.matrix_bidiagonal_decomposition(&m, upper)?;
    let mutable = |m| of(m, MatrixClass::ReceiverMutable);
    Ok(Value::Tuple(vec![mutable(u), mutable(b), mutable(v)]))
}

fn upper_hessenberg_decomposition(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let (h, p) = ctx.core.matrix_upper_hessenberg_decomposition(&m)?;
    let mutable = |m| of(m, MatrixClass::ReceiverMutable);
    Ok(Value::Tuple(vec![mutable(h), mutable(p)]))
}

/// `M.gauss_jordan_solve(B, freevar=False)`: the solution and its
/// parameters (and the free variables).
fn gauss_jordan_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let b = ctx.host.matrix(&a.value(1))?;
    let core = ctx.core;
    let r = ctx.detached(|| core.matrix_gauss_jordan_solve(&m, &b))?;
    let mut out = vec![same(r.solution), same(r.params)];
    if a.truthy(ctx, 2)? {
        out.push(Value::List(ints(r.free_vars)));
    }
    Ok(Value::Tuple(out))
}

/// A solve of `M x = rhs` by `f`, in the receiver's class.
fn solve_by(
    ctx: &Ctx<'_>,
    a: &Args,
    f: fn(&bela_core::Context, &Matrix, &Matrix) -> std::result::Result<Matrix, MatrixError>,
) -> Result<Value> {
    let m = recv(ctx, a)?;
    let rhs = ctx.host.matrix(&a.value(1))?;
    let core = ctx.core;
    Ok(same(ctx.detached(|| f(core, &m, &rhs))?))
}

fn lower_triangular_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    solve_by(ctx, a, |c, m, b| c.matrix_lower_solve(m, b))
}

fn upper_triangular_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    solve_by(ctx, a, |c, m, b| c.matrix_upper_solve(m, b))
}

fn diagonal_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    solve_by(ctx, a, |c, m, b| c.matrix_diagonal_solve_checked(m, b))
}

/// `M.cholesky_solve(rhs)`: through the receiver's own `cholesky` (a
/// sparse matrix's follows its nonzero structure).
fn cholesky_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if ctx.host.matrix_is_sparse(&a.value(0)) {
        return solve_by(ctx, a, |c, m, b| c.matrix_cholesky_solve_sparse(m, b));
    }
    solve_by(ctx, a, |c, m, b| c.matrix_cholesky_solve(m, b))
}

/// `M.LDLsolve(rhs)`, through the receiver's own `LDLdecomposition`.
fn ldl_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if ctx.host.matrix_is_sparse(&a.value(0)) {
        return solve_by(ctx, a, |c, m, b| c.matrix_ldl_solve_sparse(m, b));
    }
    solve_by(ctx, a, |c, m, b| c.matrix_ldl_solve(m, b))
}

/// `M.QRsolve(b)`: SymPy's back substitution goes through `expand_mul`,
/// which makes a nonempty result immutable (unless `dotprodsimp` is on).
fn qr_solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let rhs = ctx.host.matrix(&a.value(1))?;
    let core = ctx.core;
    let r = ctx.detached(|| core.matrix_qr_solve(&m, &rhs))?;
    if bela_matrix::dotprodsimp_state() == Some(true) || r.rows == 0 {
        return Ok(same(r));
    }
    Ok(of(r, MatrixClass::ImmutableDense))
}
