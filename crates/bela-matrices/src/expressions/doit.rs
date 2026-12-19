//! `doit` of matrix nodes, and the class dispatch of SymPy's
//! `_eval_transpose`, `_eval_adjoint`, `_eval_conjugate`, `_eval_inverse`,
//! `_eval_trace` and `_eval_determinant`.
use bela_matrix::prelude::DetContext as _;
use bela_matrix::prelude::ReduceContext as _;
use bela_matrix::prelude::SparseContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::{MatClass, class, is_explicit, is_matrix, is_square, raw, shape};
use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::matrix_data::DetMethod;
use crate::matrix_node as immutable;

thread_local! {
    static INV_EXPAND: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Whether `inv_expand` is at its default (see `crate::par`).
pub(crate) fn at_default() -> bool {
    INV_EXPAND.with(|c| c.get())
}

/// Run `f` with the `doit` hint `inv_expand` (SymPy's `Inverse.doit`
/// keeps the inverse, its argument as given, when it is False).
pub fn with_inv_expand<T>(inv_expand: bool, f: impl FnOnce() -> T) -> T {
    crate::install();
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            INV_EXPAND.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(INV_EXPAND.with(|c| c.replace(inv_expand)));
    f()
}

/// The `inv_expand` hint of the `doit` running (true by default).
pub fn inv_expand() -> bool {
    INV_EXPAND.with(|c| c.get())
}

/// `e.doit(deep=deep)`.
pub fn doit(e: &Expr, deep: bool) -> Result<Expr> {
    if deep {
        return e.context().doit(e);
    }
    doit_node(e, false)
}

/// The class's own `doit` of a node whose arguments are done already (as
/// `ctx.doit` visits them), or, with `deep` false, as given.
pub fn doit_node(e: &Expr, deep: bool) -> Result<Expr> {
    let ctx = e.context();
    let a = e.args();
    let Some(c) = class(e) else {
        return Ok(e.clone());
    };
    match c {
        MatClass::MatAdd => super::matadd::doit(e),
        MatClass::MatMul => super::matmul::doit(e),
        MatClass::MatPow => super::matpow::doit_shallow(e),
        MatClass::Inverse if !inv_expand() => Ok(e.clone()),
        MatClass::Inverse => super::matpow::inverse_doit(e),
        MatClass::Transpose => super::transpose::transpose_doit(e),
        MatClass::Adjoint => super::transpose::adjoint_doit(e),
        MatClass::MatrixElement => super::matexpr::element_doit(e),
        MatClass::OneMatrix => super::special::one(&ctx, &a[0], &a[1], true),
        MatClass::Trace if deep => Ok(eval_trace(&a[0])?.unwrap_or_else(|| e.clone())),
        MatClass::Trace => super::trace::doit(e, false),
        MatClass::Determinant => Ok(eval_determinant(&a[0])?.unwrap_or_else(|| e.clone())),
        MatClass::HadamardProduct | MatClass::HadamardPower => super::hadamard::doit(e),
        MatClass::KroneckerProduct => super::kronecker::doit(e),
        MatClass::BlockMatrix | MatClass::BlockDiagMatrix => super::blockmatrix::doit(e),
        MatClass::DiagonalMatrix | MatClass::DiagonalOf | MatClass::DiagMatrix => {
            super::diagonal::doit(e)
        }
        MatClass::FunctionMatrix => super::funcmatrix::doit(e),
        MatClass::PermutationMatrix => super::permutation::doit(e),
        MatClass::MatrixPermute => super::permutation::permute_doit(e),
        MatClass::DotProduct => super::dotproduct_doit(e),
        MatClass::Permanent if is_explicit(&a[0]) => {
            Ok(ctx.matrix_per(&immutable::to_matrix(&a[0])?)?)
        }
        MatClass::MatrixSlice => super::slice::doit(e),
        MatClass::ElementwiseApplyFunction => super::applyfunc::doit(e),
        _ => Ok(e.clone()),
    }
}

/// `transpose(e)`: of a matrix `Transpose(e).doit(deep=False)`, of a
/// scalar the `transpose` function.
pub fn transpose(e: &Expr) -> Result<Expr> {
    if !is_matrix(e) {
        return e
            .context()
            .func(crate::Func::Transpose, std::slice::from_ref(e));
    }
    Ok(eval_transpose(e)?.unwrap_or_else(|| super::transpose::transpose(&e.context(), e)))
}

/// `adjoint(e)`: of a matrix `_eval_adjoint`, of a scalar the `adjoint`
/// function.
pub fn adjoint(e: &Expr) -> Result<Expr> {
    if !is_matrix(e) {
        return e
            .context()
            .func(crate::Func::Adjoint, std::slice::from_ref(e));
    }
    eval_adjoint(e)
}

/// `conjugate(e)`: of a matrix `_eval_conjugate`.
pub fn conjugate(e: &Expr) -> Result<Expr> {
    if !is_matrix(e) {
        return Ok(e.context().conjugate_(e));
    }
    eval_conjugate(e)
}

/// `Expr._eval_transpose` of a scalar: itself if complex or infinite, its
/// conjugate if hermitian, minus that if antihermitian.
fn scalar_transpose(e: &Expr) -> Option<Expr> {
    use crate::assume::{Fact, ask};
    let ctx = e.context();
    if ask(e, Fact::Complex) == Some(true) || ask(e, Fact::Infinite) == Some(true) {
        return Some(e.clone());
    }
    if ask(e, Fact::Hermitian) == Some(true) {
        return Some(ctx.conjugate_(e));
    }
    if ask(e, Fact::Antihermitian) == Some(true) {
        return Some(ctx.neg_(&ctx.conjugate_(e)));
    }
    None
}

/// `e.as_real_imag()` of a matrix (`_eval_as_real_imag`).
pub fn as_real_imag(e: &Expr) -> Result<(Expr, Expr)> {
    let ctx = e.context();
    match class(e) {
        Some(MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix) => {
            let m = immutable::to_matrix(e)?;
            let mut re = Vec::with_capacity(m.data.len());
            let mut im = Vec::with_capacity(m.data.len());
            for x in &m.data {
                let (r, i) = ctx.as_real_imag_pub(x)?;
                re.push(r);
                im.push(i);
            }
            Ok((
                immutable::new(&ctx, m.rows, m.cols, re)?,
                immutable::new(&ctx, m.rows, m.cols, im)?,
            ))
        }
        Some(MatClass::ZeroMatrix) => Ok((e.clone(), e.clone())),
        // FunctionMatrix._eval_as_real_imag: (re(Matrix(self)), im(Matrix(self)))
        Some(MatClass::FunctionMatrix) => as_real_imag(&super::matexpr::as_explicit(e)?),
        Some(MatClass::BlockMatrix | MatClass::BlockDiagMatrix) => {
            super::blockmatrix::as_real_imag(e)
        }
        Some(MatClass::Identity | MatClass::OneMatrix | MatClass::MatrixUnit) => {
            Ok((e.clone(), super::special::zero_like(e)?))
        }
        _ => {
            use super::ops::{Op, binary};
            let c = eval_conjugate(e)?;
            let half = ctx.rat(1.into(), 2.into());
            let sum = binary(Op::Add, e, &c)?.expect("matrices");
            let re = binary(Op::Mul, &half, &sum)?.expect("matrices");
            let diff = binary(Op::Sub, e, &c)?.expect("matrices");
            let two_i = ctx.mul_(vec![ctx.int(2), ctx.imaginary_unit()]);
            let im = binary(Op::Div, &diff, &two_i)?.expect("matrices");
            Ok((re, im))
        }
    }
}

/// `e.inverse()`.
pub fn inverse(e: &Expr) -> Result<Expr> {
    if is_square(e)? == Some(false) {
        if is_explicit(e) {
            return Err(Error::NonSquare(
                "A Matrix must be square to invert.".into(),
            ));
        }
        return Err(Error::NonSquare("Inverse of non-square matrix".into()));
    }
    eval_inverse(e)
}

/// `e._eval_transpose()`; `None` for the default (an unevaluated
/// `Transpose`).
pub fn eval_transpose(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let a = e.args();
    let Some(c) = class(e) else {
        return Ok(scalar_transpose(e));
    };
    Ok(Some(match c {
        MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => {
            immutable::from_matrix_like(e, &immutable::to_matrix(e)?.transpose())
        }
        MatClass::MatAdd => super::matadd::map_terms(e, transpose)?,
        MatClass::MatMul => super::matmul::eval_transpose(e)?,
        MatClass::MatPow => super::matpow::new(&ctx, &transpose(&a[0])?, &a[1])?,
        MatClass::Inverse => super::matpow::inverse(&ctx, &transpose(&a[0])?, None)?,
        MatClass::Transpose => a[0].clone(),
        MatClass::Adjoint => conjugate(&a[0])?,
        MatClass::Identity | MatClass::GenericIdentity => e.clone(),
        MatClass::ZeroMatrix | MatClass::GenericZeroMatrix => {
            let (r, c) = shape(e)?;
            super::special::zero(&ctx, &c, &r)?
        }
        MatClass::OneMatrix => raw(&ctx, MatClass::OneMatrix, vec![a[1].clone(), a[0].clone()]),
        MatClass::MatrixUnit => super::special::unit(&ctx, &a[1], &a[0], &a[3], &a[2]),
        MatClass::HadamardProduct | MatClass::HadamardPower => {
            return super::hadamard::eval_transpose(e);
        }
        MatClass::KroneckerProduct => return super::kronecker::eval_transpose(e),
        MatClass::BlockMatrix | MatClass::BlockDiagMatrix => {
            return super::blockmatrix::eval_transpose(e);
        }
        MatClass::DiagonalMatrix | MatClass::DiagMatrix | MatClass::DiagonalOf => {
            return super::diagonal::eval_transpose(e);
        }
        MatClass::FunctionMatrix => return super::funcmatrix::eval_transpose(e),
        MatClass::PermutationMatrix => super::permutation::inverse(e)?,
        MatClass::ElementwiseApplyFunction => return super::applyfunc::eval_transpose(e),
        MatClass::Trace => e.clone(),
        MatClass::MatrixElement
        | MatClass::Determinant
        | MatClass::Permanent
        | MatClass::DotProduct => {
            return Ok(scalar_transpose(e));
        }
        _ => return Ok(None),
    }))
}

/// `e._eval_adjoint()`.
pub fn eval_adjoint(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let a = e.args();
    let default = || super::transpose::adjoint(&ctx, e);
    let Some(c) = class(e) else {
        return Ok(default());
    };
    Ok(match c {
        MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => {
            let t = immutable::from_matrix(&ctx, &immutable::to_matrix(e)?.transpose());
            eval_conjugate(&t)?
        }
        MatClass::MatAdd => super::matadd::map_terms(e, adjoint)?,
        MatClass::MatMul => super::matmul::eval_adjoint(e)?,
        MatClass::MatPow => super::matpow::new(&ctx, &adjoint(&a[0])?, &a[1])?,
        MatClass::Inverse => super::matpow::inverse(&ctx, &adjoint(&a[0])?, None)?,
        MatClass::Transpose => conjugate(&a[0])?,
        MatClass::Adjoint => a[0].clone(),
        MatClass::Identity | MatClass::GenericIdentity => e.clone(),
        MatClass::ZeroMatrix => {
            let (r, c) = shape(e)?;
            super::special::zero(&ctx, &c, &r)?
        }
        MatClass::OneMatrix => raw(&ctx, MatClass::OneMatrix, vec![a[1].clone(), a[0].clone()]),
        MatClass::MatrixUnit => super::special::unit(&ctx, &a[1], &a[0], &a[3], &a[2]),
        MatClass::HadamardProduct | MatClass::HadamardPower => super::hadamard::eval_adjoint(e)?,
        MatClass::KroneckerProduct => super::kronecker::eval_adjoint(e)?,
        MatClass::BlockMatrix | MatClass::BlockDiagMatrix => super::blockmatrix::eval_adjoint(e)?,
        MatClass::PermutationMatrix => super::permutation::inverse(e)?,
        _ => default(),
    })
}

/// `e._eval_conjugate()`.
pub fn eval_conjugate(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let a = e.args();
    let default = || {
        let t = super::transpose::transpose(&ctx, e);
        super::transpose::adjoint(&ctx, &t)
    };
    let Some(c) = class(e) else {
        return Ok(default());
    };
    Ok(match c {
        MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => {
            let m = immutable::to_matrix(e)?;
            let data = m
                .data
                .iter()
                .map(|x| {
                    if crate::matrix_data::stored(x) {
                        let v = ctx.conjugate_(x);
                        if v.as_number().is_some_and(crate::Number::is_zero) {
                            ctx.zero()
                        } else {
                            v
                        }
                    } else {
                        x.clone()
                    }
                })
                .collect();
            immutable::new(&ctx, m.rows, m.cols, data)?
        }
        MatClass::MatPow => super::matpow::new(&ctx, &conjugate(&a[0])?, &a[1])?,
        MatClass::Inverse => super::matpow::inverse(&ctx, &conjugate(&a[0])?, None)?,
        MatClass::Transpose => adjoint(&a[0])?,
        MatClass::Adjoint => transpose(&a[0])?,
        MatClass::Identity | MatClass::ZeroMatrix | MatClass::OneMatrix | MatClass::MatrixUnit => {
            e.clone()
        }
        MatClass::KroneckerProduct => super::kronecker::eval_conjugate(e)?,
        MatClass::HadamardProduct | MatClass::HadamardPower => super::hadamard::eval_conjugate(e)?,
        _ => default(),
    })
}

/// `e._eval_inverse()`.
pub fn eval_inverse(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let a = e.args();
    let default = || super::matpow::inverse(&ctx, e, None);
    let Some(c) = class(e) else {
        return default();
    };
    match c {
        // `DenseMatrix._eval_inverse` is `inv(method='GE')`,
        // `SparseMatrix._eval_inverse` is `inv(method='LDL')` (not the
        // default `DM`, which floats every entry of a Float matrix).
        MatClass::ImmutableDenseMatrix => {
            let m = immutable::to_matrix(e)?;
            Ok(immutable::from_matrix_like(e, &ctx.matrix_inverse_ge(&m)?))
        }
        MatClass::ImmutableSparseMatrix => {
            let m = immutable::to_matrix(e)?;
            if !m.is_square() {
                return Err(crate::matrix_data::MatrixError::NonSquare(
                    "A Matrix must be square to invert.".into(),
                )
                .into());
            }
            let mut p = bela_matrix::NativeElimination {
                context: &ctx,
                zero: crate::matrix_data::ZeroTest::IsZero,
            };
            ctx.verify_invertible_with(&m, &mut p)?;
            let eye = crate::matrix_data::Matrix::eye(&ctx, m.rows);
            Ok(immutable::from_matrix_like(
                e,
                &ctx.matrix_ldl_solve_sparse(&m, &eye)?,
            ))
        }
        MatClass::MatPow => super::matpow::new(&ctx, &a[0], &ctx.neg_(&a[1])),
        MatClass::Inverse => Ok(a[0].clone()),
        MatClass::DFT | MatClass::IDFT => Ok(super::fourier::inverse(e, c == MatClass::IDFT)),
        MatClass::PermutationMatrix => super::permutation::inverse(e),
        MatClass::Identity | MatClass::GenericIdentity => Ok(e.clone()),
        MatClass::ZeroMatrix => Err(Error::NonInvertible(
            "Matrix det == 0; not invertible.".into(),
        )),
        MatClass::MatrixUnit => {
            if super::special::is_1x1(&ctx, &a[0], &a[1]) == Some(true) {
                Ok(e.clone())
            } else {
                Err(Error::NonInvertible("Cannot invert this MatrixUnit".into()))
            }
        }
        MatClass::OneMatrix => match super::special::is_1x1(&ctx, &a[0], &a[1]) {
            Some(true) => super::special::identity(&ctx, &ctx.one()),
            Some(false) => Err(Error::NonInvertible(
                "Matrix det == 0; not invertible.".into(),
            )),
            None => default(),
        },
        MatClass::MatMul => super::matmul::eval_inverse(e),
        MatClass::KroneckerProduct => super::kronecker::eval_inverse(e),
        MatClass::BlockDiagMatrix => super::blockmatrix::eval_inverse(e),
        MatClass::DiagMatrix | MatClass::DiagonalMatrix => default(),
        _ => default(),
    }
}

/// `e._eval_trace()`; `None` when the trace stays unevaluated.
pub fn eval_trace(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let a = e.args();
    let Some(c) = class(e) else {
        return Ok(None);
    };
    Ok(match c {
        MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => {
            let m = immutable::to_matrix(e)?;
            Some(ctx.matrix_trace(&m)?)
        }
        MatClass::MatAdd => {
            let terms = a
                .iter()
                .map(super::trace::trace)
                .collect::<Result<Vec<_>>>()?;
            Some(ctx.doit(&ctx.add_(terms))?)
        }
        MatClass::MatMul => super::matmul::eval_trace(e)?,
        MatClass::Transpose => Some(super::trace::new(&ctx, &a[0])?),
        MatClass::Adjoint => Some(ctx.conjugate_(&super::trace::new(&ctx, &a[0])?)),
        MatClass::ZeroMatrix => Some(ctx.zero()),
        MatClass::Identity => Some(a[0].clone()),
        MatClass::OneMatrix => Some(a[0].clone()),
        // Master's unconditional zero for larger units is incorrect on the
        // diagonal. The trace is the bounded delta of the unit coordinates.
        MatClass::MatrixUnit if a[0] == a[1] => {
            let range = ctx.tuple(&[ctx.zero(), ctx.sub_(&a[0], &ctx.one())])?;
            Some(ctx.kronecker_delta(&a[2], &a[3], Some(&range))?)
        }
        MatClass::BlockMatrix | MatClass::BlockDiagMatrix => super::blockmatrix::eval_trace(e)?,
        MatClass::KroneckerProduct => super::kronecker::eval_trace(e)?,
        MatClass::FunctionMatrix => Some(super::trace::function_matrix_trace(e)?),
        _ => None,
    })
}

/// `e._eval_determinant()`; `None` only where SymPy's is (explicit matrices
/// always have one).
pub fn eval_determinant(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let a = e.args();
    let default = || super::determinant::new(&ctx, e);
    let Some(c) = class(e) else {
        return Ok(None);
    };
    Ok(Some(match c {
        MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => {
            let m = immutable::to_matrix(e)?;
            ctx.matrix_det(&m, DetMethod::Bareiss)?
        }
        MatClass::MatMul => super::matmul::eval_determinant(e)?,
        MatClass::Inverse => {
            let d = super::determinant::det(&a[0])?;
            ctx.pow_(&d, &ctx.int(-1))
        }
        MatClass::Transpose => super::determinant::det(&a[0])?,
        MatClass::ZeroMatrix => ctx.zero(),
        MatClass::Identity => ctx.one(),
        MatClass::PermutationMatrix => super::permutation::determinant(e)?,
        MatClass::OneMatrix => match super::special::is_1x1(&ctx, &a[0], &a[1]) {
            Some(true) => ctx.one(),
            Some(false) => ctx.zero(),
            None => default()?,
        },
        MatClass::BlockMatrix | MatClass::BlockDiagMatrix => {
            match super::blockmatrix::eval_determinant(e)? {
                Some(d) => d,
                None => default()?,
            }
        }
        MatClass::KroneckerProduct => match super::kronecker::eval_determinant(e)? {
            Some(d) => d,
            None => default()?,
        },
        _ => default()?,
    }))
}
