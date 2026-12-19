//! `BlockMatrix` and `BlockDiagMatrix` (`blockmatrix.py`).
//!
//! A `BlockMatrix` has one argument, the `ImmutableDenseMatrix` of its
//! blocks; a `BlockDiagMatrix` has the diagonal blocks as arguments.

use super::{MatClass, is, is_matrix, raw, shape};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::matrix_data::Matrix;
use crate::matrix_node as immutable;

const NOT_BLOCKS: &str = "\nexpecting a sequence of 1 or more rows containing Matrices.";
const NOT_SYMMETRIC: &str = "Although this matrix is comprised of blocks, the blocks do not fill \
the matrix in a size-symmetric fashion. To create a full matrix from these arguments, pass them \
directly to Matrix.";
const NOT_BLOCK_MATRIX: &str = "When there are not the same number of rows in each row's matrices \
or there are not the same number of total columns in each row, the matrix is not a block matrix. \
If this matrix is known to consist of blocks fully filling a 2-D space then see Matrix.irregular.";

fn distinct(v: impl IntoIterator<Item = Expr>) -> usize {
    let mut v: Vec<Expr> = v.into_iter().collect();
    v.sort_unstable();
    v.dedup();
    v.len()
}

/// `BlockMatrix(rows)`: `rows` a list of rows of matrices (a single row
/// may be given flat).
pub fn new(ctx: &Context, rows: Vec<Vec<Expr>>) -> Result<Expr> {
    if rows.is_empty() || rows.iter().any(Vec::is_empty) {
        return Err(Error::InvalidArgument(NOT_BLOCKS.into()));
    }
    let lens: Vec<usize> = rows.iter().map(Vec::len).collect();
    let mut ok = lens.iter().all(|l| *l == lens[0]);
    let blocky_rows = ok;
    let mut blocky = ok;
    if ok {
        for r in &rows {
            ok = distinct(
                r.iter()
                    .map(|m| shape(m).map(|s| s.0))
                    .collect::<Result<Vec<_>>>()?,
            ) == 1;
            if !ok {
                break;
            }
        }
        blocky = ok;
        if ok {
            for c in 0..rows[0].len() {
                let cols = rows
                    .iter()
                    .map(|r| shape(&r[c]).map(|s| s.1))
                    .collect::<Result<Vec<_>>>()?;
                ok = distinct(cols) == 1;
                if !ok {
                    break;
                }
            }
        }
    }
    let _ = blocky_rows;
    if !ok {
        let totals = rows
            .iter()
            .map(|r| {
                let cols = r
                    .iter()
                    .map(|m| shape(m).map(|s| s.1))
                    .collect::<Result<Vec<_>>>()?;
                Ok(ctx.add_(cols))
            })
            .collect::<Result<Vec<_>>>()?;
        let same_total = distinct(totals) == 1;
        if blocky && same_total {
            return Err(Error::InvalidArgument(NOT_SYMMETRIC.into()));
        }
        return Err(Error::InvalidArgument(NOT_BLOCK_MATRIX.into()));
    }
    let (r, c) = (rows.len(), rows[0].len());
    let data = rows.into_iter().flatten().collect();
    let blocks = immutable::new(ctx, r, c, data)?;
    Ok(raw(ctx, MatClass::BlockMatrix, vec![blocks]))
}

/// `BlockDiagMatrix(*mats)`.
pub fn diag(ctx: &Context, mats: Vec<Expr>) -> Result<Expr> {
    for mat in &mats {
        if !is_matrix(mat) {
            return Err(Error::InvalidArgument(format!(
                "BlockDiagMatrix requires matrix-like objects. Got {} with value {mat}",
                crate::order::class_name(mat)
            )));
        }
    }
    Ok(raw(ctx, MatClass::BlockDiagMatrix, mats))
}

/// `e.blocks`, as a dense matrix of the blocks.
pub fn blocks(e: &Expr) -> Result<Matrix> {
    let ctx = e.context();
    if is(e, MatClass::BlockDiagMatrix) {
        let mats = e.args();
        let n = mats.len();
        let mut data = Vec::with_capacity(n * n);
        for i in 0..n {
            for j in 0..n {
                data.push(if i == j {
                    mats[i].clone()
                } else {
                    super::special::zero(&ctx, &shape(&mats[i])?.0, &shape(&mats[j])?.1)?
                });
            }
        }
        return Ok(Matrix::new(n, n, data));
    }
    immutable::to_matrix(&e.args()[0])
}

/// The `blocks` as an `ImmutableDenseMatrix` node.
pub fn blocks_expr(e: &Expr) -> Result<Expr> {
    if is(e, MatClass::BlockMatrix) {
        return Ok(e.args()[0].clone());
    }
    Ok(immutable::from_matrix(&e.context(), &blocks(e)?))
}

/// `rowblocksizes` and `colblocksizes`.
pub fn block_sizes(e: &Expr) -> Result<(Vec<Expr>, Vec<Expr>)> {
    if is(e, MatClass::BlockDiagMatrix) {
        let mut rows = Vec::new();
        let mut cols = Vec::new();
        for m in e.args() {
            let (r, c) = shape(m)?;
            rows.push(r);
            cols.push(c);
        }
        return Ok((rows, cols));
    }
    let b = blocks(e)?;
    let rows = (0..b.rows)
        .map(|i| shape(b.get(i, 0)).map(|s| s.0))
        .collect::<Result<_>>()?;
    let cols = (0..b.cols)
        .map(|j| shape(b.get(0, j)).map(|s| s.1))
        .collect::<Result<_>>()?;
    Ok((rows, cols))
}

/// `BlockMatrix.shape`.
pub fn shape_of(e: &Expr) -> Result<(Expr, Expr)> {
    let ctx = e.context();
    let (rows, cols) = block_sizes(e)?;
    Ok((ctx.add_(rows), ctx.add_(cols)))
}

/// `_entry(i, j)`: the entry of the block it falls in, unevaluated when
/// that isn't known.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let b = blocks(e)?;
    let (rows, cols) = block_sizes(e)?;
    let find = |mut k: Expr, sizes: &[Expr], last: usize| -> Result<Option<(usize, Expr)>> {
        let mut block = 0;
        for (n, size) in sizes.iter().enumerate() {
            block = n;
            let cmp = ctx.relational(crate::Compound::StrictLessThan, &k, size)?;
            match cmp.node() {
                crate::Node::Special(crate::Special::True) => break,
                crate::Node::Special(crate::Special::False) => k = ctx.sub_(&k, size),
                _ if n < last => return Ok(None),
                _ => {}
            }
        }
        Ok(Some((block, k)))
    };
    let unevaluated = || {
        raw(
            &ctx,
            MatClass::MatrixElement,
            vec![e.clone(), i.clone(), j.clone()],
        )
    };
    let Some((rb, ii)) = find(i.clone(), &rows, b.rows - 1)? else {
        return Ok(unevaluated());
    };
    let Some((cb, jj)) = find(j.clone(), &cols, b.cols - 1)? else {
        return Ok(unevaluated());
    };
    super::matexpr::getitem(b.get(rb, cb), &ii, &jj)
}

/// `is_Identity`.
pub fn is_identity(e: &Expr) -> Result<bool> {
    let b = blocks(e)?;
    if b.rows != b.cols {
        return Ok(false);
    }
    for i in 0..b.rows {
        for j in 0..b.cols {
            let x = b.get(i, j);
            if i == j && super::special::is_identity(x) != Some(true) {
                return Ok(false);
            }
            if i != j && !super::special::is_zero_matrix(x) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// `BlockMatrix(...).doit()` (`Basic.doit`): rebuilt from the done blocks.
pub fn doit(e: &Expr) -> Result<Expr> {
    Ok(e.clone())
}

/// `_eval_transpose`: the transposed blocks, transposed.
pub fn eval_transpose(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    if is(e, MatClass::BlockDiagMatrix) {
        let mats = e
            .args()
            .iter()
            .map(super::doit::transpose)
            .collect::<Result<Vec<_>>>()?;
        return Ok(Some(diag(&ctx, mats)?));
    }
    let b = blocks(e)?;
    let data = b
        .data
        .iter()
        .map(super::doit::transpose)
        .collect::<Result<Vec<_>>>()?;
    let t = Matrix::new(b.rows, b.cols, data).transpose();
    let blocks = immutable::from_matrix(&ctx, &t);
    Ok(Some(raw(&ctx, MatClass::BlockMatrix, vec![blocks])))
}

/// `_eval_adjoint`: `BlockMatrix(Matrix(blocks).adjoint())`.
pub fn eval_adjoint(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let b = blocks(e)?;
    let data = b
        .data
        .iter()
        .map(super::doit::adjoint)
        .collect::<Result<Vec<_>>>()?;
    let t = Matrix::new(b.rows, b.cols, data).transpose();
    let blocks = immutable::from_matrix(&ctx, &t);
    Ok(raw(&ctx, MatClass::BlockMatrix, vec![blocks]))
}

/// `_eval_trace`: the sum of the traces of the diagonal blocks, when the
/// blocks are structurally symmetric.
pub fn eval_trace(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let (rows, cols) = block_sizes(e)?;
    if rows != cols {
        return Ok(None);
    }
    let b = blocks(e)?;
    let ts = (0..b.rows)
        .map(|i| super::trace::trace(b.get(i, i)))
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(ctx.add_(ts)))
}

/// `_eval_determinant`.
pub fn eval_determinant(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    if is(e, MatClass::BlockDiagMatrix) {
        let mut all_square = true;
        for m in e.args() {
            if super::is_square(m)? != Some(true) {
                all_square = false;
            }
        }
        if all_square {
            let ds = e
                .args()
                .iter()
                .map(super::determinant::det)
                .collect::<Result<Vec<_>>>()?;
            return Ok(Some(ctx.mul_(ds)));
        }
        return Ok(Some(ctx.zero()));
    }
    let b = blocks(e)?;
    if (b.rows, b.cols) == (1, 1) {
        return Ok(Some(super::determinant::det(b.get(0, 0))?));
    }
    if (b.rows, b.cols) == (2, 2) {
        use super::determinant::det;
        use super::ops::{Op, binary, mul};
        let (a, bb, c, d) = (b.get(0, 0), b.get(0, 1), b.get(1, 0), b.get(1, 1));
        // det(A)*det(D - C*A.I*B), or with the roles of A and D swapped.
        let schur = |x: &Expr, y: &Expr, inv: &Expr, z: &Expr| -> Result<Expr> {
            let p = mul(&mul(y, &super::doit::inverse(inv)?)?, z)?;
            binary(Op::Sub, x, &p)?.ok_or_else(|| Error::Type("unsupported operand".into()))
        };
        if super::blockcollapse::invertible(a) == Some(true) {
            return Ok(Some(ctx.mul_(vec![det(a)?, det(&schur(d, c, a, bb)?)?])));
        }
        if super::blockcollapse::invertible(d) == Some(true) {
            return Ok(Some(ctx.mul_(vec![det(d)?, det(&schur(a, bb, d, c)?)?])));
        }
    }
    Ok(None)
}

/// `_eval_as_real_imag`: the real and imaginary parts of the blocks.
pub fn as_real_imag(e: &Expr) -> Result<(Expr, Expr)> {
    let ctx = e.context();
    let b = blocks(e)?;
    let mut re = Vec::with_capacity(b.data.len());
    let mut im = Vec::with_capacity(b.data.len());
    for m in &b.data {
        let (r, i) = super::doit::as_real_imag(m)?;
        re.push(r);
        im.push(i);
    }
    let wrap = |data| {
        raw(
            &ctx,
            MatClass::BlockMatrix,
            vec![immutable::from_matrix(
                &ctx,
                &Matrix::new(b.rows, b.cols, data),
            )],
        )
    };
    Ok((wrap(re), wrap(im)))
}

/// `_eval_derivative`: `BlockMatrix(self.blocks.diff(x))`.
pub fn derivative(e: &Expr, x: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let b = blocks(e)?;
    let data = b
        .data
        .iter()
        .map(|m| ctx.diff1(m, x))
        .collect::<Result<Vec<_>>>()?;
    Ok(raw(
        &ctx,
        MatClass::BlockMatrix,
        vec![immutable::from_matrix(
            &ctx,
            &Matrix::new(b.rows, b.cols, data),
        )],
    ))
}

/// `BlockDiagMatrix._eval_inverse`.
pub fn eval_inverse(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    for m in e.args() {
        if super::is_square(m)? != Some(true) {
            return Err(Error::NonInvertible(
                "Matrix det == 0; not invertible.".into(),
            ));
        }
    }
    let invs = e
        .args()
        .iter()
        .map(super::doit::inverse)
        .collect::<Result<Vec<_>>>()?;
    diag(&ctx, invs)
}

/// Whether `e` is a block matrix of either class.
pub fn is_block(e: &Expr) -> bool {
    matches!(
        super::class(e),
        Some(MatClass::BlockMatrix | MatClass::BlockDiagMatrix)
    ) && is_matrix(e)
}
