//! `Identity`, `ZeroMatrix`, `OneMatrix`, and the shapeless
//! `GenericIdentity` and `GenericZeroMatrix` (`special.py`).

use super::shape::{check_dim, eq};
use super::{MatClass, class, raw, shape};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `Identity(n)`.
pub fn identity(ctx: &Context, n: &Expr) -> Result<Expr> {
    check_dim(n)?;
    Ok(raw(ctx, MatClass::Identity, vec![n.clone()]))
}

/// `ZeroMatrix(m, n)`.
pub fn zero(ctx: &Context, m: &Expr, n: &Expr) -> Result<Expr> {
    check_dim(m)?;
    check_dim(n)?;
    Ok(raw(ctx, MatClass::ZeroMatrix, vec![m.clone(), n.clone()]))
}

/// `OneMatrix(m, n, evaluate)`: with `evaluate`, a 1x1 one is `Identity(1)`.
pub fn one(ctx: &Context, m: &Expr, n: &Expr, evaluate: bool) -> Result<Expr> {
    check_dim(m)?;
    check_dim(n)?;
    if evaluate && is_1x1(ctx, m, n) == Some(true) {
        return Ok(raw(ctx, MatClass::Identity, vec![ctx.one()]));
    }
    Ok(raw(ctx, MatClass::OneMatrix, vec![m.clone(), n.clone()]))
}

/// A matrix with a single unit entry at `(i, j)` (master #25150).
/// Like upstream, construction retains symbolic dimensions and coordinates.
pub fn unit(ctx: &Context, m: &Expr, n: &Expr, i: &Expr, j: &Expr) -> Expr {
    raw(
        ctx,
        MatClass::MatrixUnit,
        vec![m.clone(), n.clone(), i.clone(), j.clone()],
    )
}

/// Range-aware entries, including symbolic row and column coordinates.
pub fn unit_entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let a = e.args();
    let range = |n: &Expr| ctx.tuple(&[ctx.zero(), ctx.sub_(n, &ctx.one())]);
    let row = ctx.kronecker_delta(i, &a[2], Some(&range(&a[0])?))?;
    let col = ctx.kronecker_delta(j, &a[3], Some(&range(&a[1])?))?;
    Ok(ctx.mul_(vec![row, col]))
}

/// `GenericIdentity()`, `MatMul()`'s value.
pub fn generic_identity(ctx: &Context) -> Expr {
    raw(ctx, MatClass::GenericIdentity, vec![])
}

/// `GenericZeroMatrix()`, `MatAdd()`'s value.
pub fn generic_zero(ctx: &Context) -> Expr {
    raw(ctx, MatClass::GenericZeroMatrix, vec![])
}

/// `ZeroMatrix(*e.shape)`.
pub fn zero_like(e: &Expr) -> Result<Expr> {
    let (r, c) = shape(e)?;
    zero(&e.context(), &r, &c)
}

/// `Eq(m, 1) & Eq(n, 1)` as a truth value, if it evaluates to one.
pub(crate) fn is_1x1(ctx: &Context, m: &Expr, n: &Expr) -> Option<bool> {
    let one = ctx.one();
    match (eq(ctx, m, &one), eq(ctx, n, &one)) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), Some(true)) => Some(true),
        _ => None,
    }
}

/// `is_Identity`: true for an identity (and a known 1x1 `OneMatrix`).
pub fn is_identity(e: &Expr) -> Option<bool> {
    match class(e)? {
        MatClass::PermutationMatrix => super::permutation::is_identity(e),
        MatClass::Identity | MatClass::GenericIdentity => Some(true),
        MatClass::OneMatrix => {
            (is_1x1(&e.context(), &e.args()[0], &e.args()[1]) == Some(true)).then_some(true)
        }
        MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => {
            // `MatrixBase.is_Identity`: ones on the diagonal, nothing stored
            // off it.
            let m = crate::matrix_node::to_matrix(e).ok()?;
            let one = |x: &Expr| x.is_one();
            Some(
                m.rows == m.cols
                    && (0..m.rows).all(|i| {
                        (0..m.cols).all(|j| {
                            let x = m.get(i, j);
                            if i == j {
                                one(x)
                            } else {
                                !crate::matrix_data::stored(x)
                            }
                        })
                    }),
            )
        }
        MatClass::BlockMatrix | MatClass::BlockDiagMatrix => {
            super::blockmatrix::is_identity(e).ok().filter(|v| *v)
        }
        _ => None,
    }
}

/// `is_ZeroMatrix`.
pub fn is_zero_matrix(e: &Expr) -> bool {
    matches!(
        class(e),
        Some(MatClass::ZeroMatrix | MatClass::GenericZeroMatrix)
    )
}

/// `Identity(n)._entry(i, j)`: 1, 0, or `KroneckerDelta(i, j, (0, n - 1))`.
pub fn identity_entry(ctx: &Context, n: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    match eq(ctx, i, j) {
        Some(true) => Ok(ctx.one()),
        Some(false) => Ok(ctx.zero()),
        None => {
            let hi = ctx.sub_(n, &ctx.one());
            let range = ctx.tuple(&[ctx.zero(), hi])?;
            ctx.kronecker_delta(i, j, Some(&range))
        }
    }
}

/// `_eval_power` of the special matrices (the exponents -1, 0, 1 are
/// handled by `MatPow.doit`).
pub(crate) fn eval_power(e: &Expr, exp: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    // SymPy's `(exp < 0) == True`: the relational's own evaluation, so
    // `-oo` counts (it is not `negative`, which implies finite).
    let negative = || ctx.is_lt(exp, &ctx.zero()) == Some(true);
    // The power 0 is the identity, and a negative one doesn't exist.
    let positive = || ctx.is_lt(&ctx.zero(), exp) == Some(true);
    Ok(match class(e) {
        Some(MatClass::Identity | MatClass::GenericIdentity) => Some(e.clone()),
        Some(MatClass::ZeroMatrix) => {
            if negative() {
                return Err(Error::NonInvertible(
                    "Matrix det == 0; not invertible".into(),
                ));
            }
            positive().then(|| e.clone())
        }
        Some(MatClass::OneMatrix) => {
            let (m, n) = (&e.args()[0], &e.args()[1]);
            if is_1x1(&ctx, m, n) == Some(true) {
                return Ok(Some(raw(&ctx, MatClass::Identity, vec![ctx.one()])));
            }
            if negative() {
                return Err(Error::NonInvertible(
                    "Matrix det == 0; not invertible".into(),
                ));
            }
            if positive() && crate::assume::ask(exp, crate::assume::Fact::Integer) == Some(true) {
                let k = ctx.pow_(m, &ctx.sub_(exp, &ctx.one()));
                return Ok(Some(super::matmul::new(&ctx, vec![k, e.clone()], true)?));
            }
            None
        }
        _ => None,
    })
}
