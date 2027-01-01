//! The matrix predicates (`sympy/assumptions/handlers/matrices.py`):
//! `Q.square`, `Q.symmetric`, `Q.invertible`, `Q.orthogonal`, ...
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::common::closed_group;
use super::{Next, Step, unknown, yes};
use crate::Result;
use crate::ask::Asker;
use crate::assume::fuzzy_and;
use crate::expr::Expr;
use crate::predicate::Pred;
use bela_matrices::expressions::MatClass;
use bela_matrices::expressions::blockmatrix;
use bela_matrices::expressions::is_matrix;
use bela_matrices::expressions::shape;
use bela_matrices::expressions::{self as mx};

fn val(v: Option<bool>) -> Result<Step> {
    Ok(Step::Value(v))
}

/// `pred(expr) in conjuncts(assumptions)`.
fn assumed(a: &Asker, p: Pred, e: &Expr) -> bool {
    let q = a.q(p, e);
    a.ctx.conjuncts(&a.assumptions).contains(&q)
}

fn is_square(e: &Expr) -> Option<bool> {
    mx::is_square(e).ok().flatten()
}

/// `expr.shape == (1, 1)`.
fn is_1x1(e: &Expr) -> bool {
    shape(e).is_ok_and(|(r, c)| r.is_one() && c.is_one())
}

/// `expr.shape in ((0, 0), (1, 1))`.
fn empty_or_1x1(e: &Expr) -> bool {
    shape(e).is_ok_and(|(r, c)| (r.is_zero() && c.is_zero()) || (r.is_one() && c.is_one()))
}

/// `factor, mmul = expr.as_coeff_mmul()`: the factor and the matrices.
fn coeff_mmul(e: &Expr) -> Result<(Expr, Vec<Expr>)> {
    let (c, m) = mx::matadd::as_coeff_mmul(e)?;
    Ok((c, m.args().to_vec()))
}

/// `all(ask(p(arg)) for arg in args)`.
fn all(a: &Asker, p: Pred, args: &[Expr]) -> Result<bool> {
    for x in args {
        if a.askp(p, x)? != Some(true) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Rank is bounded by every intermediate dimension. A chain of maps
/// preserves full rank when all are injective or all are surjective.
fn product_fullrank(a: &Asker, factor: &Expr, mats: &[Expr], e: &Expr) -> Result<Option<bool>> {
    let (rows, cols) = shape(e)?;
    let less = |x: &Expr, y: &Expr| {
        crate::assume::ask(&a.ctx.sub_(x, y), crate::assume::Fact::Negative) == Some(true)
    };
    let le = |x: &Expr, y: &Expr| x == y || less(x, y);
    let (mut injective, mut surjective) = (true, true);
    for m in mats {
        let (r, c) = shape(m)?;
        if less(&r, &rows) && less(&r, &cols) {
            return Ok(Some(false));
        }
        injective &= le(&c, &r);
        surjective &= le(&r, &c);
    }
    if a.askp(Pred::Zero, factor)? == Some(true)
        && less(&a.ctx.zero(), &rows)
        && less(&a.ctx.zero(), &cols)
    {
        return Ok(Some(false));
    }
    if (injective || surjective) && nonzero_scalar(a, factor)? && all(a, Pred::FullRank, mats)? {
        return Ok(Some(true));
    }
    Ok(None)
}

fn nonzero_scalar(a: &Asker, factor: &Expr) -> Result<bool> {
    Ok(factor.is_one()
        || a.askp(Pred::Zero, factor)? == Some(false)
            && a.askp(Pred::Complex, factor)? == Some(true))
}

/// The `MatPow` rule of most predicates: for an integer power, the base's
/// answer when the power is nonnegative or the base invertible.
fn matpow(a: &Asker, p: Pred, e: &Expr) -> Result<Step> {
    let (base, exp) = (&e.args()[0], &e.args()[1]);
    if a.askp(Pred::Integer, exp)? != Some(true) {
        return unknown();
    }
    let non_negative = a.ask_not(Pred::Negative, exp)?;
    if non_negative == Some(true)
        || (non_negative == Some(false) && a.askp(Pred::Invertible, base)? == Some(true))
    {
        return val(a.askp(p, base)?);
    }
    unknown()
}

/// `expr.on_diag` of a `MatrixSlice`.
fn on_diag(e: &Expr) -> bool {
    e.args()[1] == e.args()[2]
}

/// The `MatrixSlice` rule: the parent's answer for a slice on the diagonal.
fn slice_on_diag(a: &Asker, p: Pred, e: &Expr) -> Result<Step> {
    if !on_diag(e) {
        return unknown();
    }
    // The slice can have the property without the parent.
    if_true(a.askp(p, &e.args()[0])? == Some(true))
}

/// Whether a dimension is certainly larger than 1.
fn above_one(n: &Expr) -> bool {
    let ctx = n.context();
    crate::assume::ask(&ctx.sub_(n, &ctx.one()), crate::assume::Fact::Positive) == Some(true)
}

/// Whether a dimension is certainly not 0.
fn at_least_one(n: &Expr) -> bool {
    crate::assume::ask(n, crate::assume::Fact::Positive) == Some(true)
}

/// Whether a `OneMatrix`, of rank 1, is invertible and positive definite.
fn ones_regular(e: &Expr) -> Result<Step> {
    let (r, c) = shape(e)?;
    if is_1x1(e) {
        return yes(true);
    }
    if is_square(e) == Some(false) || above_one(&r) || above_one(&c) {
        return yes(false);
    }
    unknown()
}

/// `True` when the condition holds, else unknown.
fn if_true(b: bool) -> Result<Step> {
    if b { yes(true) } else { unknown() }
}

pub fn square(cls: &str, e: &Expr) -> Result<Step> {
    if cls == "MatrixExpr" {
        let (r, c) = shape(e)?;
        return yes(r == c);
    }
    Ok(Next)
}

pub fn symmetric(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        "MatMul" => {
            let (factor, mats) = coeff_mmul(e)?;
            if is_square(e) == Some(false) {
                return yes(false);
            }
            if let [m] = mats.as_slice() {
                let sym = a.askp(Pred::Symmetric, m)?;
                return if sym == Some(true) || nonzero_scalar(a, &factor)? {
                    val(sym)
                } else {
                    unknown()
                };
            }
            if a.askp(Pred::Diagonal, e)? == Some(true) {
                return yes(true);
            }
            if mats.len() >= 2 && mats[0] == mx::doit::transpose(&mats[mats.len() - 1])? {
                if mats.len() == 2 {
                    return yes(true);
                }
                let inner =
                    mx::matmul::new(&a.ctx.clone(), mats[1..mats.len() - 1].to_vec(), true)?;
                return if_true(a.askp(Pred::Symmetric, &inner)? == Some(true));
            }
            unknown()
        }
        "MatPow" => matpow(a, Pred::Symmetric, e),
        "MatAdd" => if_true(all(a, Pred::Symmetric, args)?),
        "MatrixSymbol" => {
            if is_square(e) != Some(true) {
                return yes(false);
            }
            if a.askp(Pred::Diagonal, e)? == Some(true) {
                return yes(true);
            }
            if_true(assumed(a, Pred::Symmetric, e))
        }
        "OneMatrix" | "ZeroMatrix" => val(a.askp(Pred::Square, e)?),
        "Inverse" | "Transpose" => val(a.askp(Pred::Symmetric, &args[0])?),
        "MatrixSlice" => {
            if a.askp(Pred::Diagonal, e)? == Some(true) {
                return yes(true);
            }
            slice_on_diag(a, Pred::Symmetric, e)
        }
        "Identity" => yes(true),
        _ => Ok(Next),
    }
}

pub fn invertible(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        "MatMul" => {
            if is_square(e) == Some(false) {
                return yes(false);
            }
            let (factor, mats) = coeff_mmul(e)?;
            if let Some(rank) = product_fullrank(a, &factor, &mats, e)? {
                return val(if rank { is_square(e) } else { Some(false) });
            }
            let (rows, cols) = shape(e)?;
            for m in &mats {
                let (r, c) = shape(m)?;
                if r == rows
                    && c == cols
                    && rows == cols
                    && a.askp(Pred::Invertible, m)? == Some(false)
                {
                    return yes(false);
                }
            }
            if nonzero_scalar(a, &factor)? && all(a, Pred::Invertible, &mats)? {
                return yes(true);
            }
            unknown()
        }
        "MatPow" => {
            let (base, exp) = (&args[0], &args[1]);
            if a.askp(Pred::Integer, exp)? != Some(true) {
                return unknown();
            }
            if crate::assume::ask(exp, crate::assume::Fact::Negative) == Some(false) {
                return val(a.askp(Pred::Invertible, base)?);
            }
            unknown()
        }
        "MatAdd" => unknown(),
        "MatrixSymbol" => {
            if is_square(e) != Some(true) {
                return yes(false);
            }
            if_true(assumed(a, Pred::Invertible, e))
        }
        "Identity" | "Inverse" => yes(true),
        "ZeroMatrix" => yes(false),
        "OneMatrix" => ones_regular(e),
        "Transpose" => val(a.askp(Pred::Invertible, &args[0])?),
        // [[0, 1], [1, 0]] is invertible, orthogonal, and unitary; its first
        // entry is not.
        "MatrixSlice" => unknown(),
        "MatrixBase" => {
            if is_square(e) != Some(true) {
                return yes(false);
            }
            let m = crate::matrix_node::to_matrix(e)?;
            yes(a.ctx.matrix_rank(&m)? == m.rows)
        }
        "BlockMatrix" => block_invertible(a, e),
        "BlockDiagMatrix" => {
            let (rows, cols) = blockmatrix::block_sizes(e)?;
            if rows != cols {
                return unknown();
            }
            let vals = args
                .iter()
                .map(|m| a.askp(Pred::Invertible, m))
                .collect::<Result<Vec<_>>>()?;
            val(fuzzy_and(vals))
        }
        "MatrixExpr" => {
            if is_square(e) != Some(true) {
                return yes(false);
            }
            unknown()
        }
        _ => Ok(Next),
    }
}

fn block_invertible(a: &Asker, e: &Expr) -> Result<Step> {
    if is_square(e) != Some(true) {
        return yes(false);
    }
    let b = blockmatrix::blocks(e)?;
    if (b.rows, b.cols) == (1, 1) {
        return val(a.askp(Pred::Invertible, b.get(0, 0))?);
    }
    let r = mx::blockcollapse::reblock_2x2(e)?;
    let b = blockmatrix::blocks(&r)?;
    if (b.rows, b.cols) == (2, 2) {
        let (aa, bb, cc, dd) = (b.get(0, 0), b.get(0, 1), b.get(1, 0), b.get(1, 1));
        use mx::ops::{Op, binary, mul};
        let complement = |x: &Expr, y: &Expr, inv: &Expr, z: &Expr| -> Result<Option<Expr>> {
            let i = match mx::doit::inverse(inv) {
                Ok(v) => v,
                Err(_) => return Ok(None),
            };
            let p = mul(&mul(y, &i)?, z)?;
            binary(Op::Sub, x, &p)
        };
        for (m, x, y, z) in [
            (aa, dd, cc, bb),
            (bb, cc, dd, aa),
            (cc, bb, aa, dd),
            (dd, aa, bb, cc),
        ] {
            if a.askp(Pred::Invertible, m)? == Some(true) {
                if let Some(s) = complement(x, y, m, z)? {
                    let v = a.askp(Pred::Invertible, &s)?;
                    if v.is_some() {
                        return val(v);
                    }
                }
            }
        }
    }
    unknown()
}

pub fn orthogonal(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    unitary_like(a, Pred::Orthogonal, cls, e)
}

pub fn unitary(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    unitary_like(a, Pred::Unitary, cls, e)
}

/// `Q.orthogonal` and `Q.unitary`, whose handlers match but for the
/// factor test (`factor == 1`, `abs(factor) == 1`) and a few classes.
fn unitary_like(a: &Asker, p: Pred, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        "MatMul" => {
            let (factor, mats) = coeff_mmul(e)?;
            let unit = if p == Pred::Orthogonal {
                factor.is_one()
            } else {
                let c = a.ctx;
                c.func(crate::Func::Abs, std::slice::from_ref(&factor))?
                    .is_one()
            };
            if all(a, p, &mats)? && unit {
                return yes(true);
            }
            if a.askp(Pred::Invertible, e)? == Some(false) {
                return yes(false);
            }
            unknown()
        }
        "MatPow" => {
            if a.askp(Pred::Integer, &args[1])? == Some(true) {
                return val(a.askp(p, &args[0])?);
            }
            unknown()
        }
        "MatAdd" if p == Pred::Orthogonal => {
            if_true(args.len() == 1 && a.askp(p, &args[0])? == Some(true))
        }
        "MatrixSymbol" => {
            if is_square(e) != Some(true) || a.askp(Pred::Invertible, e)? == Some(false) {
                return yes(false);
            }
            if_true(assumed(a, p, e))
        }
        "Identity" => yes(true),
        "DFT" if p == Pred::Unitary => yes(true),
        "ZeroMatrix" => yes(false),
        "Inverse" | "Transpose" => val(a.askp(p, &args[0])?),
        "MatrixSlice" => unknown(),
        "Factorization" => factorization(p, e),
        _ => Ok(Next),
    }
}

/// `_Factorization(predicate, expr)`: true when the factor has it.
fn factorization(p: Pred, e: &Expr) -> Result<Step> {
    let c = mx::class(e).expect("a factorization");
    if_true(mx::factorizations::predicates(c).contains(&p))
}

pub fn fullrank(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    match cls {
        "MatMul" => {
            let (factor, mats) = coeff_mmul(e)?;
            val(product_fullrank(a, &factor, &mats, e)?)
        }
        "MatPow" => {
            let (base, exp) = (&args[0], &args[1]);
            if a.askp(Pred::Integer, exp)? == Some(true)
                && a.ask_not(Pred::Negative, exp)? == Some(true)
            {
                return val(a.askp(Pred::FullRank, base)?);
            }
            unknown()
        }
        "Identity" => yes(true),
        "ZeroMatrix" => yes(false),
        "OneMatrix" => {
            // The rank is 1.
            let (r, c) = shape(e)?;
            if r.is_one() || c.is_one() {
                yes(true)
            } else if above_one(&r) && above_one(&c) {
                yes(false)
            } else {
                unknown()
            }
        }
        "Inverse" | "Transpose" => val(a.askp(Pred::FullRank, &args[0])?),
        "MatrixSlice" => {
            // Whole rows or columns of an invertible matrix are independent.
            let (r, c) = shape(e)?;
            let (rows, cols) = shape(&args[0])?;
            if_true(
                (r == rows || c == cols)
                    && (a.askp(Pred::Invertible, &args[0])? == Some(true)
                        || a.askp(Pred::Orthogonal, &args[0])? == Some(true)),
            )
        }
        _ => Ok(Next),
    }
}

pub fn positive_definite(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    let p = Pred::PositiveDefinite;
    match cls {
        "MatMul" => {
            let (factor, mats) = coeff_mmul(e)?;
            if a.askp(Pred::Invertible, e)? == Some(false) {
                return yes(false);
            }
            if a.askp(Pred::Positive, &factor)? != Some(true) {
                return unknown();
            }
            if (mats.len() == 1 || all(a, Pred::Diagonal, &mats)?) && all(a, p, &mats)? {
                return yes(true);
            }
            if let [first, inner @ .., last] = mats.as_slice()
                && (*first == mx::doit::adjoint(last)?
                    || (*first == mx::doit::transpose(last)?
                        && a.askp(Pred::RealElements, last)? == Some(true)))
            {
                let (rows, cols) = shape(last)?;
                let injective = a.askp(Pred::Invertible, last)? == Some(true)
                    || ((cols == rows
                        || crate::assume::ask(
                            &a.ctx.sub_(&rows, &cols),
                            crate::assume::Fact::Positive,
                        ) == Some(true))
                        && a.askp(Pred::FullRank, last)? == Some(true));
                if injective
                    && (inner.is_empty()
                        || a.askp(p, &mx::matmul::new(a.ctx, inner.to_vec(), true)?)? == Some(true))
                {
                    return yes(true);
                }
            }
            unknown()
        }
        "MatPow" => if_true(
            a.askp(Pred::Real, &args[1])? == Some(true) && a.askp(p, &args[0])? == Some(true),
        ),
        "MatAdd" => if_true(all(a, p, args)?),
        "MatrixSymbol" => {
            if is_square(e) != Some(true) {
                return yes(false);
            }
            if_true(assumed(a, p, e))
        }
        "Identity" => yes(true),
        "ZeroMatrix" => yes(false),
        "OneMatrix" => ones_regular(e),
        "Inverse" | "Transpose" => val(a.askp(p, &args[0])?),
        "MatrixSlice" => slice_on_diag(a, p, e),
        _ => Ok(Next),
    }
}

/// `Q.upper_triangular` (`upper`) and `Q.lower_triangular`.
pub fn triangular(a: &Asker, upper: bool, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    let (p, other) = if upper {
        (Pred::UpperTriangular, Pred::LowerTriangular)
    } else {
        (Pred::LowerTriangular, Pred::UpperTriangular)
    };
    match cls {
        "MatMul" => {
            let (_, mats) = mx::matmul::as_coeff_matrices(e)?;
            if_true(all(a, p, &mats)?)
        }
        "MatAdd" => if_true(all(a, p, args)?),
        "MatPow" => matpow(a, p, e),
        "MatrixSymbol" => if_true(assumed(a, p, e)),
        "Identity" | "ZeroMatrix" => yes(true),
        "OneMatrix" => {
            let (r, c) = shape(e)?;
            if is_1x1(e) {
                yes(true)
            } else if above_one(&r) && above_one(&c) {
                yes(false)
            } else {
                unknown()
            }
        }
        "Transpose" => val(a.askp(other, &args[0])?),
        "Inverse" => val(a.askp(p, &args[0])?),
        "MatrixSlice" => slice_on_diag(a, p, e),
        "Factorization" => factorization(p, e),
        _ => Ok(Next),
    }
}

pub fn diagonal(a: &Asker, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    let p = Pred::Diagonal;
    match cls {
        "MatMul" => {
            if empty_or_1x1(e) {
                return yes(true);
            }
            let (_, mats) = mx::matmul::as_coeff_matrices(e)?;
            if_true(all(a, p, &mats)?)
        }
        "MatPow" => matpow(a, p, e),
        "MatAdd" => if_true(all(a, p, args)?),
        "MatrixSymbol" => {
            if empty_or_1x1(e) {
                return yes(true);
            }
            if_true(assumed(a, p, e))
        }
        "OneMatrix" => {
            let (r, c) = shape(e)?;
            if is_1x1(e) {
                yes(true)
            } else if (above_one(&r) && at_least_one(&c)) || (above_one(&c) && at_least_one(&r)) {
                yes(false)
            } else {
                unknown()
            }
        }
        "Inverse" | "Transpose" => val(a.askp(p, &args[0])?),
        "MatrixSlice" => {
            if empty_or_1x1(e) {
                return yes(true);
            }
            slice_on_diag(a, p, e)
        }
        "DiagonalMatrix" | "DiagMatrix" | "Identity" | "ZeroMatrix" => yes(true),
        "Factorization" => factorization(p, e),
        _ => Ok(Next),
    }
}

/// `Q.integer_elements`, `Q.real_elements` and `Q.complex_elements`.
pub fn elements(a: &Asker, p: Pred, cls: &str, e: &Expr) -> Result<Step> {
    let args = e.args();
    let scalar = match p {
        Pred::IntegerElements => Pred::Integer,
        Pred::RealElements => Pred::Real,
        _ => Pred::Complex,
    };
    match cls {
        "Determinant" | "HadamardProduct" | "MatAdd" | "Trace" | "Transpose" => {
            val(closed_group(a, e, p)?)
        }
        "Factorization" if p != Pred::IntegerElements => val(closed_group(a, e, p)?),
        "DFT" if p == Pred::ComplexElements => yes(true),
        "Inverse" if p == Pred::ComplexElements => val(closed_group(a, e, p)?),
        "MatPow" if p == Pred::IntegerElements => {
            let (base, exp) = (&args[0], &args[1]);
            if a.askp(Pred::Integer, exp)? != Some(true) {
                return unknown();
            }
            if crate::assume::ask(exp, crate::assume::Fact::Negative) == Some(false) {
                return val(a.askp(p, base)?);
            }
            unknown()
        }
        "MatPow" => matpow(a, p, e),
        "Identity" | "OneMatrix" | "ZeroMatrix" if p == Pred::IntegerElements => yes(true),
        "MatMul" => {
            let (factor, mats) = coeff_mmul(e)?;
            if a.askp(scalar, &factor)? != Some(true) {
                return unknown();
            }
            // Non-membership survives division only by a unit of the
            // entry domain. Otherwise factors can cancel or become zero.
            if let [m] = mats.as_slice()
                && (factor.is_one()
                    || factor.as_number().is_some_and(|n| n.is_minus_one())
                    || p != Pred::IntegerElements && nonzero_scalar(a, &factor)?)
            {
                return val(a.askp(p, m)?);
            }
            if_true(all(a, p, &mats)?)
        }
        "MatrixSlice" => if_true(a.askp(p, &args[0])? == Some(true)),
        "BlockMatrix" => {
            let b = blockmatrix::blocks(e)?;
            if_true(all(a, p, &b.data)?)
        }
        _ => Ok(Next),
    }
}

/// `Q.integer`, `Q.real`, `Q.complex` of a `Determinant`, `MatrixElement`
/// or `Trace`: the elements of the matrix.
pub fn scalar_of_elements(a: &Asker, p: Pred, cls: &str, e: &Expr) -> Result<Option<Step>> {
    if !matches!(cls, "Determinant" | "MatrixElement" | "Trace") {
        return Ok(None);
    }
    let q = match p {
        Pred::Integer => Pred::IntegerElements,
        Pred::Real => Pred::RealElements,
        _ => Pred::ComplexElements,
    };
    Ok(Some(val(a.askp(q, &e.args()[0])?)?))
}

/// `Q.positive` of a `Trace`, `Determinant` or `MatrixElement` (on the
/// diagonal) of a positive definite matrix.
pub fn positive_of(a: &Asker, cls: &str, e: &Expr) -> Result<Option<Step>> {
    let args = e.args();
    let pd = |m: &Expr| a.askp(Pred::PositiveDefinite, m);
    Ok(Some(match cls {
        "Trace" | "Determinant" => if_true(pd(&args[0])? == Some(true))?,
        "MatrixElement" => if_true(args[1] == args[2] && pd(&args[0])? == Some(true))?,
        _ => return Ok(None),
    }))
}

/// The dispatch classes of a matrix node, most specific first (SymPy's
/// MRO, without the scalar classes `Add` and `Mul` that `MatAdd` and
/// `MatMul` also derive from).
pub fn mro(c: MatClass) -> Vec<&'static str> {
    let tail = ["MatrixExpr", "Expr", "Basic", "object"];
    let head: &[&'static str] = match c {
        MatClass::ImmutableDenseMatrix => &["ImmutableDenseMatrix", "MatrixBase"],
        MatClass::ImmutableSparseMatrix => &["ImmutableSparseMatrix", "MatrixBase"],
        MatClass::Inverse => &["Inverse", "MatPow"],
        MatClass::GenericIdentity => &["GenericIdentity", "Identity"],
        MatClass::GenericZeroMatrix => &["GenericZeroMatrix", "ZeroMatrix"],
        MatClass::BlockDiagMatrix => &["BlockDiagMatrix", "BlockMatrix"],
        MatClass::IDFT => &["IDFT", "DFT"],
        c if mx::factorizations::is_factorization(c) => mx::factorizations::mro(c),
        c if c.is_scalar() => return vec![c.name(), "Expr", "Basic", "object"],
        c => return std::iter::once(c.name()).chain(tail).collect(),
    };
    head.iter().copied().chain(tail).collect()
}

/// Whether a matrix predicate has nothing to say about a scalar.
pub fn is_matrix_pred(p: Pred) -> bool {
    matches!(
        p,
        Pred::Square
            | Pred::Symmetric
            | Pred::Invertible
            | Pred::Orthogonal
            | Pred::Unitary
            | Pred::FullRank
            | Pred::PositiveDefinite
            | Pred::UpperTriangular
            | Pred::LowerTriangular
            | Pred::Diagonal
            | Pred::IntegerElements
            | Pred::RealElements
            | Pred::ComplexElements
    )
}

/// `ask(Q.invertible(e))` with no assumptions but the global ones in
/// effect (as the block matrix inversion asks).
pub fn invertible_plain(a: &Asker, e: &Expr) -> Result<Option<bool>> {
    if !is_matrix(e) {
        return Ok(None);
    }
    a.ask_plain(&a.q(Pred::Invertible, e))
}

/// `Q.hermitian` and `Q.antihermitian` (`anti`) of a matrix. For an
/// expression, what its operands are known to be; for an explicit matrix,
/// whether `M[i, j] == conjugate(M[j, i])` (or its negative) for every
/// entry; `None` for the classes these handlers don't cover.
pub fn hermitian(a: &Asker, anti: bool, cls: &str, e: &Expr) -> Result<Option<Step>> {
    if cls == "MatMul" {
        let (factor, mats) = coeff_mmul(e)?;
        let (same, other) = if anti {
            (Pred::Antihermitian, Pred::Hermitian)
        } else {
            (Pred::Hermitian, Pred::Antihermitian)
        };
        let holds = if let [m] = mats.as_slice() {
            // Both matrix predicates include the zero matrix. The scalar
            // theory's negative answers need not hold for matrix operands.
            (a.askp(Pred::Real, &factor)? == Some(true) && a.askp(same, m)? == Some(true))
                || (a.askp(Pred::Imaginary, &factor)? == Some(true)
                    && a.askp(other, m)? == Some(true))
        } else {
            false
        };
        return Ok(Some(if_true(holds)?));
    }
    if !mx::is_explicit(e) {
        if !is_matrix(e) {
            return Ok(None);
        }
        let p = if anti {
            Pred::Antihermitian
        } else {
            Pred::Hermitian
        };
        let args = e.args();
        // The rules for scalars, where Hermitian means real, don't hold for
        // matrices: what isn't known here stays open.
        return Ok(Some(match cls {
            "MatAdd" => if_true(all(a, p, args)?)?,
            "Inverse" | "Transpose" | "Adjoint" => if_true(a.askp(p, &args[0])? == Some(true))?,
            "MatPow" => if_true(
                !anti
                    && a.askp(Pred::Integer, &args[1])? == Some(true)
                    && a.askp(p, &args[0])? == Some(true),
            )?,
            "Identity" => if_true(!anti)?,
            "ZeroMatrix" => if_true(is_square(e) == Some(true))?,
            "OneMatrix" => if_true(!anti && is_square(e) == Some(true))?,
            "MatrixExpr" => unknown()?,
            _ => Next,
        }));
    }
    match cls {
        "MatrixBase" => {
            let c = e.context();
            let m = crate::matrix_node::to_matrix(e)?;
            let mut rv = Some(true);
            for i in 0..m.rows {
                for j in i..m.cols {
                    let mut conj = c.conjugate_(m.get(j, i));
                    if anti {
                        conj = c.neg_(&conj);
                    }
                    let eq = c.relational(crate::Compound::Equality, m.get(i, j), &conj)?;
                    match eq.node() {
                        crate::Node::Special(crate::Special::True) => {}
                        crate::Node::Special(crate::Special::False) => {
                            return Ok(Some(yes(false)?));
                        }
                        _ => rv = None,
                    }
                }
            }
            Ok(Some(if rv.is_some() { yes(true)? } else { Next }))
        }
        "object" => Ok(Some(unknown()?)),
        _ => Ok(Some(Next)),
    }
}
