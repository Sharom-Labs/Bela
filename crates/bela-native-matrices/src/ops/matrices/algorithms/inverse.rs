//! Inverses, minors, cofactors and the determinant aliases.
use bela_matrix::prelude::DetContext as _;
use bela_matrix::prelude::FunctionsContext as _;
use bela_matrix::prelude::SolveContext as _;
use bela_matrix::prelude::SparseContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

use bela_core::matrix_data::Matrix;
use bela_core::matrix_data::MatrixError;
use bela_core::{Error, Expr};

use super::elimination::{CallbackPolicy, det_of};
use super::shape::{non_square, submatrix};
use super::{matrix_method, of, recv, same};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Ty, opt, pos};
use crate::{MatrixClass, Value};

pub const SELF: crate::op::Param = pos("self", Ty::Matrix);
pub const ISZERO: crate::op::Param = opt("iszerofunc", Ty::Callable, Lit::Name("_iszero"));
pub const METHOD: crate::op::Param = opt("method", Ty::Str, Lit::Str("berkowitz"));

matrix_method!(
    INV,
    "inv",
    &[
        SELF,
        opt("method", Ty::Any, Lit::None),
        ISZERO,
        opt("try_block_diag", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Matrix,
    inv
);

macro_rules! inverse_alias {
    ($stat:ident, $name:literal, $kernel:ident, $method:literal) => {
        matrix_method!($stat, $name, &[SELF, ISZERO], Ty::Matrix, $kernel);
        fn $kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
            inv_by(ctx, &a.value(0), &Value::str($method), a.value(1), false)
        }
    };
}

inverse_alias!(INVERSE_GE, "inverse_GE", inverse_ge, "GE");
inverse_alias!(INVERSE_ADJ, "inverse_ADJ", inverse_adj, "ADJ");
inverse_alias!(INVERSE_LU, "inverse_LU", inverse_lu, "LU");
inverse_alias!(INVERSE_BLOCK, "inverse_BLOCK", inverse_block, "BLOCK");
inverse_alias!(INVERSE_CH, "inverse_CH", inverse_ch, "CH");
inverse_alias!(INVERSE_LDL, "inverse_LDL", inverse_ldl, "LDL");
matrix_method!(
    INVERSE_QR,
    "inverse_QR",
    &[SELF, ISZERO],
    Ty::Matrix,
    inverse_qr
);

/// `M.QRsolve(M.eye(M.rows))`: QRsolve's rows pass through `expand_mul`,
/// which makes the result an `ImmutableDenseMatrix`, or an
/// `ImmutableSparseMatrix` for a sparse receiver.
pub fn inverse_qr(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let sparse = ctx.host.matrix_is_sparse(&receiver);
    let m = ctx.host.matrix(&receiver)?;
    let (r, _) = inverse(ctx, &m, &Value::str("QR"), a.value(1), false, sparse)?;
    let class = if sparse {
        MatrixClass::ImmutableSparse
    } else {
        MatrixClass::ImmutableDense
    };
    Ok(of(r, class))
}

matrix_method!(
    MINOR,
    "minor",
    &[SELF, pos("i", Ty::Int), pos("j", Ty::Int), METHOD],
    Ty::Expr,
    minor
);
matrix_method!(
    MINOR_ENTRY,
    "minorEntry",
    &[SELF, pos("i", Ty::Int), pos("j", Ty::Int), METHOD],
    Ty::Expr,
    minor
);
matrix_method!(
    COFACTOR,
    "cofactor",
    &[SELF, pos("i", Ty::Int), pos("j", Ty::Int), METHOD],
    Ty::Expr,
    cofactor
);
matrix_method!(
    COFACTOR_MATRIX,
    "cofactor_matrix",
    &[SELF, METHOD],
    Ty::Matrix,
    cofactor_matrix
);
matrix_method!(
    COFACTOR_MATRIX_ALIAS,
    "cofactorMatrix",
    &[SELF, METHOD],
    Ty::Matrix,
    cofactor_matrix
);
matrix_method!(ADJUGATE, "adjugate", &[SELF, METHOD], Ty::Matrix, adjugate);

macro_rules! det_alias {
    ($stat:ident, $name:literal, $kernel:ident, $method:literal) => {
        matrix_method!($stat, $name, &[SELF], Ty::Expr, $kernel);
        fn $kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
            det_of(ctx, &a.value(0), &Value::str($method), Value::None).map(Value::Expr)
        }
    };
}

det_alias!(BERKOWITZ_DET, "berkowitz_det", berkowitz_det, "berkowitz");
det_alias!(DET_BAREIS, "det_bareis", det_bareis, "bareiss");
det_alias!(
    DET_LU_DECOMPOSITION,
    "det_LU_decomposition",
    det_lu_decomposition,
    "lu"
);

/// `M.inv(method=None, iszerofunc=_iszero, try_block_diag=False)`.
pub fn inv(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let block = a.truthy(ctx, 3)?;
    inv_by(ctx, &a.value(0), &a.value(1), a.value(2), block)
}

/// The method name of an `inv` method argument (None for `None`; a
/// non-string never names a method).
pub fn method_name(ctx: &Ctx<'_>, v: &Value) -> Option<Option<String>> {
    match v {
        Value::None => Some(None),
        Value::Str(s) => Some(Some(s.to_string())),
        other => ctx.host.str_arg(other).map(Some),
    }
}

pub fn inv_by(
    ctx: &Ctx<'_>,
    receiver: &Value,
    method: &Value,
    zero: Value,
    block: bool,
) -> Result<Value> {
    let m = ctx.host.matrix(receiver)?;
    let sparse = ctx.host.matrix_is_sparse(receiver);
    Ok(match inverse(ctx, &m, method, zero, block, sparse)? {
        (m, true) => of(m, MatrixClass::MutableDense),
        (m, false) => same(m),
    })
}

/// The inverse, and whether it is the module-level `diag` of the blocks'
/// inverses (a `MutableDenseMatrix`).
pub fn inverse(
    ctx: &Ctx<'_>,
    m: &Matrix,
    method: &Value,
    zero: Value,
    block: bool,
    sparse: bool,
) -> Result<(Matrix, bool)> {
    if !m.is_square() {
        return Err(crate::error::transport(MatrixError::NonSquare(
            "A Matrix must be square to invert.".into(),
        )));
    }
    if block {
        let blocks = ctx
            .core
            .matrix_diag_blocks(m)
            .iter()
            .map(|b| inverse(ctx, b, method, zero.clone(), false, sparse).map(|r| r.0))
            .collect::<Result<Vec<_>>>()?;
        return Ok((block_diag(ctx, &blocks), true));
    }
    let name = method_name(ctx, method);
    let custom = !ctx.host.is_builtin(&zero, "_iszero");
    match name.as_ref().map(|n| n.as_deref()) {
        Some(Some(solve @ ("CH" | "LDL" | "QR"))) => {
            let core = ctx.core;
            if solve == "LDL" && sparse && !custom && m.rows >= 4 {
                // For an invertible square matrix A, (A^H A) X = A^H
                // is equivalent to A X = I. The exact polynomial solve
                // avoids expanding the Gram entries and verifies its own
                // pivots. On failure keep the original LDL diagnostics.
                if let Ok(Some(inv)) = ctx.detached(|| core.matrix_inverse_ge_polynomial(m)) {
                    return Ok((inv, false));
                }
            }
            let mut p = CallbackPolicy::new(ctx, zero, Value::None);
            p.run(|core, p| core.verify_invertible_with(m, p))?;
            let eye = Matrix::eye(ctx.core, m.rows);
            // The receiver's own solve: a sparse matrix's follows its
            // nonzero structure.
            let r = ctx.detached(|| match solve {
                "CH" if sparse => core.matrix_cholesky_solve_sparse(m, &eye),
                "LDL" if sparse => core.matrix_ldl_solve_sparse(m, &eye),
                "CH" => core.matrix_cholesky_solve(m, &eye),
                "LDL" => core.matrix_ldl_solve(m, &eye),
                _ => core.matrix_qr_solve(m, &eye),
            })?;
            Ok((r, false))
        }
        Some(Some("DM")) => Ok((ctx.core.matrix_inv_method_dm(m)?, false)),
        Some(None) if !custom => Ok((ctx.core.matrix_inv(m)?, false)),
        Some(Some("GE")) if !custom => {
            let mut p = CallbackPolicy::new(ctx, Value::Builtin("_iszero"), Value::None);
            if let Some(inv) = p.run(|core, _| Ok(core.matrix_inverse_ge_polynomial(m)?))? {
                return Ok((inv, false));
            }
            Ok((p.run(|core, p| core.matrix_inverse_with(m, "GE", p))?, false))
        }
        Some(n @ (None | Some("GE" | "ADJ" | "LU" | "BLOCK"))) => {
            let zero = if custom {
                zero
            } else {
                Value::Builtin("_iszero")
            };
            let mut p = CallbackPolicy::new(ctx, zero, Value::None);
            let method = n.unwrap_or("GE");
            Ok((p.run(|core, p| core.matrix_inverse_with(m, method, p))?, false))
        }
        Some(Some("DMNC")) => Err(NativeError::Core(Error::NotImplemented(
            "inv(method='DMNC')".into(),
        ))),
        _ => Err(NativeError::Core(Error::InvalidArgument(
            "Inversion method unrecognized".into(),
        ))),
    }
}

/// The block diagonal matrix of `blocks` (SymPy's `diag(*blocks)`).
pub fn block_diag(ctx: &Ctx<'_>, blocks: &[Matrix]) -> Matrix {
    let rows: usize = blocks.iter().map(|b| b.rows).sum();
    let cols: usize = blocks.iter().map(|b| b.cols).sum();
    let mut out = Matrix::zeros(ctx.core, rows, cols);
    let (mut r0, mut c0) = (0, 0);
    for b in blocks {
        for i in 0..b.rows {
            for j in 0..b.cols {
                out.data[(r0 + i) * cols + c0 + j] = b.get(i, j).clone();
            }
        }
        r0 += b.rows;
        c0 += b.cols;
    }
    out
}

/// `M.minor(i, j, method)`: the determinant of the minor submatrix.
pub fn minor(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    if !m.is_square() {
        return Err(non_square());
    }
    let (i, j) = (a.int(ctx, 1)?, a.int(ctx, 2)?);
    minor_of(ctx, &m, i, j, &a.value(3)).map(Value::Expr)
}

pub fn minor_of(ctx: &Ctx<'_>, m: &Matrix, i: i64, j: i64, method: &Value) -> Result<Expr> {
    let sub = matrix_owner::values::from_arc(std::sync::Arc::new((
        submatrix(ctx, m, i, j)?,
        MatrixClass::Receiver,
    )));
    det_of(ctx, &sub, method, Value::None)
}

/// `(-1)**((i + j) % 2) * M.minor(i, j, method)`.
pub fn cofactor_of(ctx: &Ctx<'_>, m: &Matrix, i: i64, j: i64, method: &Value) -> Result<Expr> {
    if !m.is_square() || m.rows < 1 {
        return Err(non_square());
    }
    let minor = minor_of(ctx, m, i, j, method)?;
    let sign = ctx
        .core
        .integer(bela_core::Integer::from(if (i + j).rem_euclid(2) == 1 {
            -1i64
        } else {
            1
        }));
    // This is Python numeric multiplication, not the Mul constructor:
    // Float._new canonicalizes a computed floating zero to Integer(0).
    Ok(ctx.core.py_mul(&sign, &minor)?)
}

pub fn cofactor(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    let (i, j) = (a.int(ctx, 1)?, a.int(ctx, 2)?);
    cofactor_of(ctx, &m, i, j, &a.value(3)).map(Value::Expr)
}

pub fn cofactors(ctx: &Ctx<'_>, m: &Matrix, method: &Value) -> Result<Matrix> {
    if !m.is_square() {
        return Err(non_square());
    }
    let mut data = Vec::with_capacity(m.rows * m.cols);
    let evaluate = bela_core::parameters::evaluate();
    for i in 0..m.rows {
        for j in 0..m.cols {
            if evaluate {
                data.push(cofactor_of(ctx, m, i as i64, j as i64, method)?);
                continue;
            }
            // `M._new(rows, cols, f)` calls `f` with sympified indices,
            // so under `evaluate(False)` the sign stays
            // `(-1)**Mod(i + j, 2)`, unevaluated.
            if m.rows < 1 {
                return Err(non_square());
            }
            let minor = minor_of(ctx, m, i as i64, j as i64, method)?;
            let int = |k: usize| ctx.core.integer(bela_core::Integer::from(k as i64));
            let c = ctx.core;
            let sum = c.add_unevaluated(vec![int(i), int(j)])?;
            let parity = c.mod_unevaluated(&sum, &int(2));
            let sign = c.pow_unevaluated(&c.integer(bela_core::Integer::from(-1i64)), &parity)?;
            data.push(c.mul_unevaluated(vec![sign, minor])?);
        }
    }
    Ok(Matrix::new(m.rows, m.cols, data))
}

pub fn cofactor_matrix(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(same(cofactors(ctx, &m, &a.value(1))?))
}

pub fn adjugate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = recv(ctx, a)?;
    Ok(same(cofactors(ctx, &m, &a.value(1))?.transpose()))
}
