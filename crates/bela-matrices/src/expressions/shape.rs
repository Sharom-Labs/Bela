//! Shapes of matrix expressions and SymPy's shape checks
//! (`sympy/matrices/expressions/_shape.py`, `MatrixExpr._check_dim`).

use super::{MatClass, as_int, class, is_matrix};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};

/// `e.shape`: `(rows, cols)` of a matrix.
pub fn shape(e: &Expr) -> Result<(Expr, Expr)> {
    let ctx = e.context();
    let a = e.args();
    if crate::ext::head(e).is_some_and(|h| {
        h.family != crate::ext::families::MAT && crate::ext::family(h.family).is_matrix(h)
    }) {
        return bela_core::shape::matrix_shape(e);
    }
    let Some(c) = class(e) else {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'shape'",
            crate::order::class_name(e)
        )));
    };
    Ok(match c {
        MatClass::ImmutableDenseMatrix
        | MatClass::ImmutableSparseMatrix
        | MatClass::ZeroMatrix
        | MatClass::OneMatrix
        | MatClass::MatrixUnit
        | MatClass::FunctionMatrix => (a[0].clone(), a[1].clone()),
        MatClass::MatrixSymbol => (a[1].clone(), a[2].clone()),
        MatClass::Identity | MatClass::DFT | MatClass::IDFT => (a[0].clone(), a[0].clone()),
        MatClass::Factorization
        | MatClass::LofLU
        | MatClass::UofLU
        | MatClass::LofCholesky
        | MatClass::UofCholesky
        | MatClass::QofQR
        | MatClass::RofQR
        | MatClass::EigenVectors
        | MatClass::EigenValues
        | MatClass::UofSVD
        | MatClass::SofSVD
        | MatClass::VofSVD
        | MatClass::MatrixPermute => return shape(&a[0]),
        // MatrixSolve.shape: self.vector.shape
        MatClass::MatrixSolve => return shape(&a[1]),
        MatClass::CompanionMatrix => {
            let n = super::companion::size(e)?;
            (n.clone(), n)
        }
        MatClass::PermutationMatrix => {
            let n = super::permutation::size(e)?;
            (n.clone(), n)
        }
        MatClass::GenericIdentity => {
            return Err(Error::Type(
                "GenericIdentity does not have a specified shape".into(),
            ));
        }
        MatClass::GenericZeroMatrix => {
            return Err(Error::Type(
                "GenericZeroMatrix does not have a specified shape".into(),
            ));
        }
        MatClass::MatAdd | MatClass::HadamardProduct => shape(&a[0])?,
        MatClass::MatMul => {
            let mats: Vec<&Expr> = a.iter().filter(|x| is_matrix(x)).collect();
            let first = mats
                .first()
                .ok_or_else(|| Error::Index("list index out of range".into()))?;
            (shape(first)?.0, shape(mats[mats.len() - 1])?.1)
        }
        MatClass::MatPow | MatClass::Inverse | MatClass::DiagonalMatrix => shape(&a[0])?,
        MatClass::ElementwiseApplyFunction => shape(&a[1])?,
        MatClass::HadamardPower => super::hadamard::power_shape(e)?,
        MatClass::Transpose | MatClass::Adjoint => {
            let (r, c) = shape(&a[0])?;
            (c, r)
        }
        MatClass::KroneckerProduct => {
            let mut rows = Vec::new();
            let mut cols = Vec::new();
            for m in a.iter() {
                let (r, c) = shape(m)?;
                rows.push(r);
                cols.push(c);
            }
            (ctx.mul_(rows), ctx.mul_(cols))
        }
        MatClass::BlockMatrix | MatClass::BlockDiagMatrix => super::blockmatrix::shape_of(e)?,
        MatClass::DiagonalOf => super::diagonal::diagonal_of_shape(e)?,
        MatClass::DiagMatrix => super::diagonal::diag_matrix_shape(e)?,
        MatClass::MatrixSlice => super::slice::shape_of(e)?,
        MatClass::MatrixElement
        | MatClass::Trace
        | MatClass::Determinant
        | MatClass::Permanent
        | MatClass::DotProduct => {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'shape'",
                c.name()
            )));
        }
    })
}

/// `validate_matadd_integer(*args)`.
pub fn validate_matadd(args: &[Expr]) -> Result<()> {
    let mut rows = Vec::new();
    let mut cols = Vec::new();
    for a in args {
        let (r, c) = shape(a)?;
        rows.push(r);
        cols.push(c);
    }
    let mismatch = |v: &[Expr]| {
        let mut ints: Vec<i64> = v.iter().filter_map(as_int).collect();
        ints.sort_unstable();
        ints.dedup();
        ints.len() > 1
    };
    let tuple = |v: &[Expr]| {
        let s: Vec<String> = v.iter().map(ToString::to_string).collect();
        if s.len() == 1 {
            format!("({},)", s[0])
        } else {
            format!("({})", s.join(", "))
        }
    };
    if mismatch(&rows) {
        return Err(Error::Shape(format!(
            "Matrices have mismatching shape: {}",
            tuple(&rows)
        )));
    }
    if mismatch(&cols) {
        return Err(Error::Shape(format!(
            "Matrices have mismatching shape: {}",
            tuple(&cols)
        )));
    }
    Ok(())
}

/// `validate_matmul_integer(*matrices)`.
pub fn validate_matmul(mats: &[Expr]) -> Result<()> {
    for w in mats.windows(2) {
        let (i, j) = (shape(&w[0])?.1, shape(&w[1])?.0);
        if let (Some(crate::Number::Integer(a)), Some(crate::Number::Integer(b))) =
            (i.as_number(), j.as_number())
            && a != b
        {
            return Err(Error::Shape(format!(
                "('Matrices are not aligned', {a}, {b})"
            )));
        }
    }
    Ok(())
}

/// `Eq(a, b)` evaluated: `Some(true)` or `Some(false)` when it evaluates to
/// a truth value.
pub(crate) fn eq(ctx: &Context, a: &Expr, b: &Expr) -> Option<bool> {
    let r = ctx.relational(crate::expr::Compound::Equality, a, b).ok()?;
    match r.node() {
        Node::Special(crate::expr::Special::True) => Some(true),
        Node::Special(crate::expr::Special::False) => Some(false),
        _ => None,
    }
}

pub use bela_core::shape::{check_dim, explicit_array_shape, is_explicit_array_class, shape_attr};
