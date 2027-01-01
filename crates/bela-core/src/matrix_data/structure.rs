//! Joining, inserting, deleting, reshaping and permuting rows and columns,
//! and the elementary row and column operations (SymPy's
//! `MatrixShaping` and `MatrixOperations`, `sympy/matrices/matrixbase.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use super::{MResult, Matrix, MatrixError};
use crate::expr::{Context, Expr};

fn shape_error(what: &str, a: usize, b: usize) -> MatrixError {
    MatrixError::Shape(format!(
        "The matrices have incompatible number of {what} ({a} and {b})"
    ))
}

/// A Python index into `0..n`: negative counts from the end, then clamped
/// as `row_insert` does.
fn clamp_pos(pos: i64, n: usize) -> usize {
    let n = n as i64;
    let p = if pos < 0 { n + pos } else { pos };
    p.clamp(0, n) as usize
}

impl Matrix {
    /// Stored entries in native row-major order. Numeric Integer(0) is absent;
    /// Float(0) and symbolic entries remain distinct stored values.
    pub fn stored_items(&self) -> impl Iterator<Item = ((usize, usize), &Expr)> {
        self.data
            .iter()
            .enumerate()
            .filter(|(_, e)| super::stored(e))
            .map(|(k, e)| ((k / self.cols, k % self.cols), e))
    }
    /// RepMatrix wraps exact numeric domains in a conversion map; EXRAW
    /// exposes the underlying generator directly.
    pub fn nonzero_iterator_name(&self) -> &'static str {
        super::EntryDomain::for_matrix(self).iterator_name()
    }
    /// Swap already-normalized row indices without rebuilding storage.
    pub fn swap_rows_checked(&mut self, i: usize, j: usize) -> MResult<()> {
        if i >= self.rows || j >= self.rows {
            return Err(MatrixError::Index("row index out of range".into()));
        }
        self.swap_rows(i, j);
        Ok(())
    }
    /// Swap already-normalized column indices without rebuilding storage.
    pub fn swap_cols_checked(&mut self, i: usize, j: usize) -> MResult<()> {
        if i >= self.cols || j >= self.cols {
            return Err(MatrixError::Index("column index out of range".into()));
        }
        self.swap_cols(i, j);
        Ok(())
    }
    /// Domain-matrix mutation canonicalizes numeric zero, including Float(0).
    pub fn fill(&mut self, value: Expr) {
        let value = if value.as_number().is_some_and(crate::Number::is_zero)
            || matches!(value.node(), crate::Node::Special(crate::Special::False))
        {
            value.context().zero()
        } else {
            value
        };
        self.data.fill(value);
    }
    /// `M.row_join(other)`.
    pub fn row_join(&self, other: &Matrix) -> MResult<Matrix> {
        if self.cols == 0 && self.rows != other.rows {
            return Matrix {
                rows: other.rows,
                cols: 0,
                data: vec![],
            }
            .row_join(other);
        }
        if self.rows != other.rows {
            return Err(shape_error("rows", self.rows, other.rows));
        }
        Ok(self.hstack(other))
    }

    /// `M.col_join(other)`.
    pub fn col_join(&self, other: &Matrix) -> MResult<Matrix> {
        if self.rows == 0 && self.cols != other.cols {
            return Matrix {
                rows: 0,
                cols: other.cols,
                data: vec![],
            }
            .col_join(other);
        }
        if self.cols != other.cols {
            return Err(shape_error("columns", self.cols, other.cols));
        }
        let mut data = self.data.clone();
        data.extend(other.data.iter().cloned());
        Ok(Matrix::new(self.rows + other.rows, self.cols, data))
    }

    /// `M.row_insert(pos, other)`; an empty `M` gives `other`.
    pub fn row_insert(&self, pos: i64, other: &Matrix) -> MResult<Matrix> {
        // The rows of a matrix without columns still count.
        if self.data.is_empty() && (self.rows == 0 || self.cols != other.cols) {
            return Ok(other.clone());
        }
        let pos = clamp_pos(pos, self.rows);
        if self.cols != other.cols {
            return Err(shape_error("columns", self.cols, other.cols));
        }
        let c = self.cols;
        let mut data = self.data[..pos * c].to_vec();
        data.extend(other.data.iter().cloned());
        data.extend(self.data[pos * c..].iter().cloned());
        Ok(Matrix::new(self.rows + other.rows, c, data))
    }

    /// `M.col_insert(pos, other)`; an empty `M` gives `other`.
    pub fn col_insert(&self, pos: i64, other: &Matrix) -> MResult<Matrix> {
        if self.data.is_empty() && (self.cols == 0 || self.rows != other.rows) {
            return Ok(other.clone());
        }
        let pos = clamp_pos(pos, self.cols);
        if self.rows != other.rows {
            return Err(shape_error("rows", self.rows, other.rows));
        }
        let left = self.slice(0..self.rows, 0..pos);
        let right = self.slice(0..self.rows, pos..self.cols);
        Ok(left.hstack(other).hstack(&right))
    }

    /// `M.row_del(i)` of an immutable matrix: the matrix without row `i`.
    pub fn without_row(&self, i: i64) -> MResult<Matrix> {
        let n = self.rows as i64;
        let i = if i < 0 { i + n } else { i };
        if !(0..n).contains(&i) {
            return Err(MatrixError::Index(format!("Row {i} is out of range.")));
        }
        let rows: Vec<usize> = (0..self.rows).filter(|&r| r as i64 != i).collect();
        Ok(self.extract(&rows, &(0..self.cols).collect::<Vec<_>>()))
    }

    /// `M.col_del(j)` of an immutable matrix.
    pub fn without_col(&self, j: i64) -> MResult<Matrix> {
        let n = self.cols as i64;
        let j = if j < 0 { j + n } else { j };
        if !(0..n).contains(&j) {
            return Err(MatrixError::Index(format!("Column {j} is out of range.")));
        }
        let cols: Vec<usize> = (0..self.cols).filter(|&c| c as i64 != j).collect();
        Ok(self.extract(&(0..self.rows).collect::<Vec<_>>(), &cols))
    }

    /// `M.reshape(rows, cols)`.
    pub fn reshape(&self, rows: usize, cols: usize) -> MResult<Matrix> {
        if rows.checked_mul(cols) != Some(self.data.len()) {
            return Err(MatrixError::Value(format!(
                "Invalid reshape parameters {rows} {cols}"
            )));
        }
        Ok(Matrix::new(rows, cols, self.data.clone()))
    }

    /// `M.vec()`: the columns stacked into one column.
    pub fn vec(&self) -> Matrix {
        let t = self.transpose();
        Matrix::new(t.data.len(), 1, t.data)
    }

    /// `M.diagonal(k)`: the `k`-th diagonal as a row.
    pub fn diagonal(&self, k: i64) -> MResult<Matrix> {
        // Negating i64::MIN panics in checked builds. Conversion must also
        // reject offsets wider than usize rather than select a wrong
        // diagonal by truncation on 32-bit targets.
        let start = usize::try_from(k.unsigned_abs()).unwrap_or(usize::MAX);
        let (mut r, mut c) = if k > 0 { (0, start) } else { (start, 0) };
        // SymPy's loop reads `self[r, c]` before it can stop at the edge:
        // an offset past the edge fails in the indexing (`a2idx`).
        if r != self.rows && c != self.cols {
            let past = if r > self.rows {
                Some(r)
            } else if c > self.cols {
                Some(c)
            } else {
                None
            };
            if let Some(i) = past {
                let shown = if i == usize::MAX {
                    k.unsigned_abs().to_string()
                } else {
                    i.to_string()
                };
                return Err(MatrixError::Index(format!(
                    "Index out of range: a[{shown}]"
                )));
            }
        }
        let mut rv = Vec::new();
        while r < self.rows && c < self.cols {
            rv.push(self.get(r, c).clone());
            r += 1;
            c += 1;
        }
        if rv.is_empty() && !(k == 0 && (self.rows == 0 || self.cols == 0)) {
            return Err(MatrixError::Value(format!(
                "\nThe {k} diagonal is out of range [{}, {}]",
                1_i128 - self.rows as i128,
                self.cols as i128 - 1
            )));
        }
        Ok(Matrix::new(1, rv.len(), rv))
    }

    /// `M.rot90(k)`.
    pub fn rot90(&self, k: i64) -> Matrix {
        let flip_rows = |m: &Matrix| {
            let rows: Vec<usize> = (0..m.rows).rev().collect();
            m.extract(&rows, &(0..m.cols).collect::<Vec<_>>())
        };
        let flip_cols = |m: &Matrix| {
            let cols: Vec<usize> = (0..m.cols).rev().collect();
            m.extract(&(0..m.rows).collect::<Vec<_>>(), &cols)
        };
        match k.rem_euclid(4) {
            0 => self.clone(),
            1 => flip_rows(self).transpose(),
            2 => flip_cols(&flip_rows(self)),
            _ => flip_cols(self).transpose(),
        }
    }

    /// `M.upper_triangular(k)` (`upper`) and `M.lower_triangular(k)`.
    pub fn triangular_part(&self, c: &Context, k: i64, upper: bool) -> Matrix {
        let data = (0..self.rows)
            .flat_map(|i| (0..self.cols).map(move |j| (i as i64, j as i64)))
            .map(|(i, j)| {
                let keep = if upper { i + k <= j } else { i + k >= j };
                if keep {
                    self.get(i as usize, j as usize).clone()
                } else {
                    c.zero()
                }
            })
            .collect();
        Matrix::new(self.rows, self.cols, data)
    }

    /// `M.vech(diagonal)`: the lower triangle, column by column (the
    /// symmetry check is the caller's).
    pub fn vech(&self, diagonal: bool) -> Matrix {
        let c = self.cols;
        let start = usize::from(!diagonal);
        let v: Vec<Expr> = (0..c)
            .flat_map(|j| (j + start..c).map(move |i| (i, j)))
            .map(|(i, j)| self.get(i, j).clone())
            .collect();
        Matrix::new(v.len(), 1, v)
    }

    /// The rows (or columns) taken in the order of `mapping`.
    pub fn permuted(&self, mapping: &[usize], rows: bool) -> MResult<Matrix> {
        // SymPy reads `self[mapping[i], j]` entry by entry, so a cycle
        // through `max_index` (one past the end) fails at its first use.
        let (n, other) = if rows {
            (self.rows, self.cols)
        } else {
            (self.cols, self.rows)
        };
        if other > 0 {
            if let Some(&bad) = mapping[..n].iter().find(|&&t| t >= n) {
                return Err(MatrixError::Index(format!("Index out of range: a[{bad}]")));
            }
        }
        let data = (0..self.rows)
            .flat_map(|i| (0..self.cols).map(move |j| (i, j)))
            .map(|(i, j)| {
                if rows {
                    self.get(mapping[i], j).clone()
                } else {
                    self.get(i, mapping[j]).clone()
                }
            })
            .collect();
        Ok(Matrix::new(self.rows, self.cols, data))
    }
}

/// The map `M.permute(perm)` applies: from an array form (`array`), or
/// from cycles composed left to right (reversed for `forward`), on
/// `0..=max_index`.
pub fn permutation_map(
    perm: &[Vec<i64>],
    cycles: bool,
    forward: bool,
    max_index: usize,
) -> MResult<Vec<usize>> {
    if !perm
        .iter()
        .flatten()
        .all(|&t| 0 <= t && t as usize <= max_index)
    {
        return Err(MatrixError::Index("`swap` indices out of range.".into()));
    }
    if cycles {
        let mut mapping: Vec<usize> = (0..=max_index).collect();
        let order: Vec<&Vec<i64>> = if forward {
            perm.iter().rev().collect()
        } else {
            perm.iter().collect()
        };
        for ci in order {
            let mut seen = ci.clone();
            seen.sort_unstable();
            seen.dedup();
            if seen.len() != ci.len() {
                return Err(MatrixError::Value(
                    "All elements must be unique in a cycle.".into(),
                ));
            }
            let n = ci.len();
            let next = |v: usize| {
                ci.iter()
                    .position(|&t| t as usize == v)
                    .map_or(v, |p| ci[(p + 1) % n] as usize)
            };
            mapping = mapping.into_iter().map(next).collect();
        }
        return Ok(mapping);
    }
    let arr: Vec<i64> = perm.iter().flatten().copied().collect();
    let mut sorted = arr.clone();
    sorted.sort_unstable();
    if sorted != (0..arr.len() as i64).collect::<Vec<_>>() {
        return Err(MatrixError::Value(format!(
            "Integers 0 through {} must be present.",
            arr.len() as i64 - 1
        )));
    }
    let mut mapping: Vec<usize> = arr.iter().map(|&t| t as usize).collect();
    mapping.extend(arr.len()..=max_index);
    Ok(mapping)
}

/// An elementary row or column operation: `n->kn`, `n<->m`, `n->n+km`.
#[derive(Clone, Debug)]
pub enum ElementaryOp {
    /// A validated numeric selector matches no callback coordinates.
    Copy,
    /// `n->kn`: line `n` times `k`.
    Scale(usize, Expr),
    /// `n<->m`.
    Swap(usize, usize),
    /// `n->n+km`: line `n` plus `k` times line `m`.
    AddMultiple(usize, Expr, usize),
}

impl Context {
    /// `M.elementary_row_op(...)` (`rows`) and `M.elementary_col_op(...)`.
    pub fn matrix_elementary_op(&self, m: &Matrix, op: &ElementaryOp, rows: bool) -> Matrix {
        self.matrix_elementary_op_try(
            m,
            op,
            rows,
            |a, b| Ok(self.op_mul(a, b)),
            |a, b| Ok(self.op_add(a, b)),
        )
        .expect("infallible expression operations")
    }

    /// Checked scalar operations preserve typed arithmetic errors and stop at
    /// the first failing entry without changing the source matrix.
    pub fn matrix_elementary_op_try(
        &self,
        m: &Matrix,
        op: &ElementaryOp,
        rows: bool,
        multiply: impl Fn(&Expr, &Expr) -> crate::Result<Expr>,
        add: impl Fn(&Expr, &Expr) -> crate::Result<Expr>,
    ) -> crate::Result<Matrix> {
        let get = |i: usize, j: usize| m.get(i, j).clone();
        let data = (0..m.rows)
            .flat_map(|i| (0..m.cols).map(move |j| (i, j)))
            .map(|(i, j)| {
                let line = if rows { i } else { j };
                let at = |other: usize| if rows { get(other, j) } else { get(i, other) };
                match op {
                    ElementaryOp::Scale(n, k) if line == *n => multiply(k, &get(i, j)),
                    ElementaryOp::Swap(a, b) if line == *a => Ok(at(*b)),
                    ElementaryOp::Swap(a, b) if line == *b => Ok(at(*a)),
                    ElementaryOp::AddMultiple(n, k, other) if line == *n => {
                        add(&get(i, j), &multiply(k, &at(*other))?)
                    }
                    _ => Ok(get(i, j)),
                }
            })
            .collect::<crate::Result<Vec<_>>>()?;
        Ok(Matrix::new(m.rows, m.cols, data))
    }
}

#[cfg(test)]
#[path = "structure/mutation_tests.rs"]
mod mutation_tests;

#[cfg(test)]
#[path = "structure/traversal_tests.rs"]
mod traversal_tests;
