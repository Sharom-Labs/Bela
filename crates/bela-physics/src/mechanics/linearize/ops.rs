//! Python's matrix operations as `Linearizer` uses them: the shape
//! checks of `+` and `*`, `Matrix([...])` of blocks, slices.
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// `zeros(r, c)`, SymPy's `ValueError` for a negative dimension.
pub fn zeros(c: &Context, r: i64, cols: i64) -> Result<Matrix> {
    if r < 0 || cols < 0 {
        return Err(Error::InvalidArgument(format!(
            "Cannot create a {r} x {cols} matrix. Both dimensions must be positive"
        )));
    }
    Ok(Matrix::zeros(c, r as usize, cols as usize))
}

pub(super) fn eye(c: &Context, n: i64) -> Result<Matrix> {
    if n < 0 {
        return Err(Error::InvalidArgument(format!(
            "Cannot create a {n} x {n} matrix. Both dimensions must be positive"
        )));
    }
    Ok(Matrix::eye(c, n as usize))
}

pub(super) fn shape(m: &Matrix) -> String {
    format!("({}, {})", m.rows, m.cols)
}

/// `a + b` of matrices.
pub fn add(c: &Context, a: &Matrix, b: &Matrix) -> Result<Matrix> {
    if (a.rows, a.cols) != (b.rows, b.cols) {
        return Err(Error::Shape(format!(
            "Matrix size mismatch: {} + {}.",
            shape(a),
            shape(b)
        )));
    }
    Ok(c.matrix_add(a, b))
}

/// `a - b` of matrices (`a + (-b)`).
pub fn sub(c: &Context, a: &Matrix, b: &Matrix) -> Result<Matrix> {
    add(c, a, &c.matrix_neg(b))
}

/// `a * b` of matrices.
pub fn mul(c: &Context, a: &Matrix, b: &Matrix) -> Result<Matrix> {
    if a.cols != b.rows {
        return Err(Error::Shape(format!(
            "Matrix size mismatch: {} * {}.",
            shape(a),
            shape(b)
        )));
    }
    Ok(c.matrix_multiply(a, b, None))
}

/// `Matrix([m1, m2, ...])` of matrices: stacked, the empty ones (no rows
/// and no columns) skipped.
pub fn stack(ms: &[&Matrix]) -> Result<Matrix> {
    let mut ncol: Vec<usize> = Vec::new();
    for m in ms {
        if (m.rows != 0 || m.cols != 0) && !ncol.contains(&m.cols) {
            ncol.push(m.cols);
        }
    }
    match ncol[..] {
        [] => Ok(Matrix::new(0, 0, vec![])),
        [0] => Err(Error::ZeroDivision("division by zero".into())),
        [cols] => {
            let data: Vec<Expr> = ms.iter().flat_map(|m| m.data.iter().cloned()).collect();
            Ok(Matrix::new(data.len() / cols, cols, data))
        }
        _ => Err(Error::InvalidArgument("mismatched dimensions".into())),
    }
}

/// [`stack`] of blocks some of which are `None` (SymPy's `Matrix([None,
/// M])`): a `None` beside a block with a shape is SymPy's mismatch; a
/// `None` alone makes a matrix of `None`, which bela does not hold.
pub(super) fn stack_opt(ms: &[Option<&Matrix>]) -> Result<Matrix> {
    if ms.iter().all(Option::is_some) {
        return stack(&ms.iter().flatten().copied().collect::<Vec<_>>());
    }
    if ms.iter().flatten().any(|m| m.rows != 0 || m.cols != 0) {
        return Err(Error::InvalidArgument("mismatched dimensions".into()));
    }
    Err(Error::NotImplemented(
        "non-Expr objects in a Matrix: NoneType".into(),
    ))
}

/// A truthy matrix (`len(M) != 0`).
pub(super) fn truthy(m: &Matrix) -> bool {
    m.rows * m.cols != 0
}

/// `M[:, start:end]` with Python's slice bounds.
pub(super) fn columns(m: &Matrix, start: i64, end: i64) -> Matrix {
    let n = m.cols as i64;
    let clamp = |i: i64| -> usize {
        let i = if i < 0 { n + i } else { i };
        i.clamp(0, n) as usize
    };
    let (a, b) = (clamp(start), clamp(end));
    let b = b.max(a);
    let mut data = Vec::with_capacity(m.rows * (b - a));
    for r in 0..m.rows {
        for j in a..b {
            data.push(m.get(r, j).clone());
        }
    }
    Matrix::new(m.rows, b - a, data)
}
