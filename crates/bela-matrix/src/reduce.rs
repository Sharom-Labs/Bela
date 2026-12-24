//! Row reduction, from `sympy/matrices/reductions.py`,
//! `sympy/matrices/subspaces.py` and `_inv_GE` in
//! `sympy/matrices/inverse.py`.
//!
//! Ported from SymPy 1.14. Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::det::ZeroTest;
use super::{MResult, Matrix, MatrixError};
use crate::expr::Expr;

/// The result of `_row_reduce`: the reduced matrix, the pivot columns and
/// the row swaps.
pub struct RowReduced {
    pub matrix: Matrix,
    pub pivots: Vec<usize>,
    pub swaps: Vec<(usize, usize)>,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ReduceContext {
    /// `_row_reduce_list(mat, rows, cols, one, iszerofunc=_iszero,
    /// simpfunc=_simplify, ...)` with `dotprodsimp` as the intermediate
    /// simplification.
    fn matrix_row_reduce(
        &self,
        m: &Matrix,
        normalize_last: bool,
        normalize: bool,
        zero_above: bool,
    ) -> MResult<RowReduced>;
    fn matrix_row_reduce_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        normalize_last: bool,
        normalize: bool,
        zero_above: bool,
        policy: &mut P,
    ) -> Result<RowReduced, P::Error>;
    /// `M.rref(normalize_last=...)`: the reduced row echelon form and the
    /// pivot columns. (SymPy reduces matrices of rationals over `QQ`; the
    /// reduced form is unique, so the generic routine gives the same.)
    fn matrix_rref(&self, m: &Matrix, normalize_last: bool) -> MResult<(Matrix, Vec<usize>)>;
    /// `M.echelon_form(with_pivots=True)`.
    fn matrix_echelon_form(&self, m: &Matrix) -> MResult<(Matrix, Vec<usize>)>;
    /// `M.rank()`.
    fn matrix_rank(&self, m: &Matrix) -> MResult<usize>;
    /// `M.nullspace()`: a basis, as column vectors.
    fn matrix_nullspace(&self, m: &Matrix) -> MResult<Vec<Matrix>>;
    /// `M.columnspace()`: the pivot columns of `M`.
    fn matrix_columnspace(&self, m: &Matrix) -> MResult<Vec<Matrix>>;
    /// `M.rowspace()`: the nonzero rows of the echelon form.
    fn matrix_rowspace(&self, m: &Matrix) -> MResult<Vec<Matrix>>;
    /// `M.inverse_GE()`: reduce `[M | I]`.
    fn matrix_inverse_ge(&self, m: &Matrix) -> MResult<Matrix>;
    fn matrix_rref_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        last: bool,
        p: &mut P,
    ) -> Result<(Matrix, Vec<usize>), P::Error>;
    fn matrix_rank_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        p: &mut P,
    ) -> Result<usize, P::Error>;
    fn matrix_basis_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        kind: &str,
        p: &mut P,
    ) -> Result<Vec<Matrix>, P::Error>;
}

impl ReduceContext for crate::Context {
    fn matrix_row_reduce(
        &self,
        m: &Matrix,
        normalize_last: bool,
        normalize: bool,
        zero_above: bool,
    ) -> MResult<RowReduced> {
        self.matrix_row_reduce_with(
            m,
            normalize_last,
            normalize,
            zero_above,
            &mut super::NativeElimination {
                context: self,
                zero: ZeroTest::IsZero,
            },
        )
    }
    fn matrix_row_reduce_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        normalize_last: bool,
        normalize: bool,
        zero_above: bool,
        policy: &mut P,
    ) -> Result<RowReduced, P::Error> {
        let (rows, cols) = (m.rows, m.cols);
        let mut mat = m.data.clone();
        let one = self.one();
        let isimp = |e: Expr| self.isimp_on(&e);
        let (mut piv_row, mut piv_col) = (0, 0);
        let mut pivot_cols = vec![];
        let mut swaps = vec![];
        while piv_col < cols && piv_row < rows {
            let col: Vec<Expr> = (piv_row..rows)
                .map(|r| mat[r * cols + piv_col].clone())
                .collect();
            let p = self.find_pivot_with(&col, policy)?;
            for (offset, val) in p.newly_determined {
                mat[(offset + piv_row) * cols + piv_col] = val;
            }
            if p.undecided {
                return Err(MatrixError::from(crate::Context::undecided_divisor()).into());
            }
            let (Some(offset), Some(mut pivot_val)) = (p.offset, p.value) else {
                piv_col += 1;
                continue;
            };
            pivot_cols.push(piv_col);
            if offset != 0 {
                let (a, b) = (piv_row, offset + piv_row);
                for k in 0..cols {
                    mat.swap(a * cols + k, b * cols + k);
                }
                swaps.push((a, b));
            }
            // Row scaling is on the LEFT. Fraction-free cross cancellation
            // is valid only for a commutative pivot; normalize others first.
            if !normalize_last
                || crate::assume::ask(&pivot_val, crate::assume::Fact::Commutative) != Some(true)
            {
                let (i, j) = (piv_row, piv_col);
                mat[i * cols + j] = one.clone();
                for e in &mut mat[i * cols + j + 1..(i + 1) * cols] {
                    *e = isimp(self.op_mul(&self.op_div(&one, &pivot_val), e));
                }
                pivot_val = one.clone();
            }
            for row in 0..rows {
                if row == piv_row || (!zero_above && row < piv_row) {
                    continue;
                }
                let val = mat[row * cols + piv_col].clone();
                let tested = policy.test(&val)?;
                if policy.truth(&tested)? {
                    continue;
                }
                // cross_cancel(pivot_val, row, val, piv_row)
                for k in 0..cols {
                    let (p, q) = (row * cols + k, piv_row * cols + k);
                    let v = self.op_sub(
                        &self.op_mul(&pivot_val, &mat[p]),
                        &self.op_mul(&val, &mat[q]),
                    );
                    mat[p] = isimp(v);
                }
            }
            piv_row += 1;
        }
        if normalize_last && normalize {
            for (piv_i, &piv_j) in pivot_cols.iter().enumerate() {
                let pivot_val = mat[piv_i * cols + piv_j].clone();
                mat[piv_i * cols + piv_j] = one.clone();
                for e in &mut mat[piv_i * cols + piv_j + 1..(piv_i + 1) * cols] {
                    *e = isimp(self.op_mul(&self.op_div(&one, &pivot_val), e));
                }
            }
        }
        Ok(RowReduced {
            matrix: Matrix::new(rows, cols, mat),
            pivots: pivot_cols,
            swaps,
        })
    }
    fn matrix_rref(&self, m: &Matrix, normalize_last: bool) -> MResult<(Matrix, Vec<usize>)> {
        if let Some(r) = self.rref_qq(m) {
            return Ok(r);
        }
        let r = self.matrix_row_reduce(m, normalize_last, true, true)?;
        Ok((r.matrix, r.pivots))
    }
    fn matrix_echelon_form(&self, m: &Matrix) -> MResult<(Matrix, Vec<usize>)> {
        let r = self.matrix_row_reduce(m, true, false, false)?;
        Ok((r.matrix, r.pivots))
    }
    fn matrix_rank(&self, m: &Matrix) -> MResult<usize> {
        if m.rows == 0 || m.cols == 0 {
            return Ok(0);
        }
        let zeros: Vec<Option<bool>> = m.data.iter().map(|x| self.is_zero_fact(x)).collect();
        if (m.rows <= 1 || m.cols <= 1) && zeros.contains(&Some(false)) {
            return Ok(1);
        }
        if m.rows == 2 && m.cols == 2 {
            if !zeros.contains(&Some(false)) && !zeros.contains(&None) {
                return Ok(0);
            }
            if let Ok(d) = self.matrix_det(m, super::DetMethod::Bareiss) {
                let dz = self.is_zero_fact(&d);
                if dz == Some(true) && zeros.contains(&Some(false)) {
                    return Ok(1);
                }
                if dz == Some(false) {
                    return Ok(2);
                }
            }
        }
        // _permute_complexity_right
        let mut complexity: Vec<(usize, usize)> = (0..m.cols)
            .map(|j| {
                let c = (0..m.rows)
                    .filter(|&i| self.is_zero_fact(m.get(i, j)).is_none())
                    .count();
                (c, j)
            })
            .collect();
        complexity.sort();
        let perm: Vec<usize> = complexity.into_iter().map(|(_, j)| j).collect();
        let rows: Vec<usize> = (0..m.rows).collect();
        let mat = m.extract(&rows, &perm);
        Ok(self
            .matrix_row_reduce(&mat, true, false, false)?
            .pivots
            .len())
    }
    fn matrix_nullspace(&self, m: &Matrix) -> MResult<Vec<Matrix>> {
        let (reduced, pivots) = self.matrix_rref(m, true)?;
        let free: Vec<usize> = (0..m.cols).filter(|i| !pivots.contains(i)).collect();
        Ok(free
            .into_iter()
            .map(|fv| {
                let mut vec = vec![self.zero(); m.cols];
                vec[fv] = self.one();
                for (piv_row, &piv_col) in pivots.iter().enumerate() {
                    vec[piv_col] = self.op_sub(&vec[piv_col], reduced.get(piv_row, fv));
                }
                Matrix::new(m.cols, 1, vec)
            })
            .collect())
    }
    fn matrix_columnspace(&self, m: &Matrix) -> MResult<Vec<Matrix>> {
        let (_, pivots) = self.matrix_echelon_form(m)?;
        Ok(pivots
            .into_iter()
            .map(|j| Matrix::new(m.rows, 1, m.col(j)))
            .collect())
    }
    fn matrix_rowspace(&self, m: &Matrix) -> MResult<Vec<Matrix>> {
        let (reduced, pivots) = self.matrix_echelon_form(m)?;
        Ok((0..pivots.len())
            .map(|i| Matrix::new(1, m.cols, reduced.row(i).to_vec()))
            .collect())
    }
    fn matrix_inverse_ge(&self, m: &Matrix) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare(
                "A Matrix must be square to invert.".into(),
            ));
        }
        let n = m.rows;
        let big = m.hstack(&Matrix::eye(self, n));
        let (red, pivots) = self.matrix_rref_with(
            &big,
            true,
            &mut super::NativeElimination {
                context: self,
                zero: ZeroTest::IsZero,
            },
        )?;
        if !pivots.iter().take(n).copied().eq(0..n) {
            return Err(MatrixError::NonInvertible(
                "Matrix det == 0; not invertible.".into(),
            ));
        }
        Ok(red.slice(0..n, n..2 * n))
    }
    fn matrix_rref_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        last: bool,
        p: &mut P,
    ) -> Result<(Matrix, Vec<usize>), P::Error> {
        if let Some(r) = self.rref_qq(m) {
            return Ok(r);
        }
        let r = self.matrix_row_reduce_with(m, last, true, true, p)?;
        Ok((r.matrix, r.pivots))
    }
    fn matrix_rank_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        p: &mut P,
    ) -> Result<usize, P::Error> {
        if m.rows == 0 || m.cols == 0 {
            return Ok(0);
        }
        if m.rows <= 1 || m.cols <= 1 || (m.rows == 2 && m.cols == 2) {
            let zs = m
                .data
                .iter()
                .map(|e| p.test(e))
                .collect::<Result<Vec<_>, _>>()?;
            let contains_false = |p: &P| -> Result<bool, P::Error> {
                for z in &zs {
                    if p.eq(z, false)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            };
            let contains_none = |p: &P| -> Result<bool, P::Error> {
                for z in &zs {
                    if p.eq_none(z)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            };
            if m.rows <= 1 || m.cols <= 1 {
                if contains_false(p)? {
                    return Ok(1);
                }
            } else {
                if !contains_false(p)? && !contains_none(p)? {
                    return Ok(0);
                }
                let d = self
                    .matrix_det(m, super::DetMethod::Bareiss)
                    .map_err(P::Error::from)?;
                let z = p.test(&d)?;
                if p.truth(&z)? && contains_false(p)? {
                    return Ok(1);
                }
                let z = p.test(&d)?;
                if p.false_identity(&z) {
                    return Ok(2);
                }
            }
        }

        let mut cs = vec![];
        for j in 0..m.cols {
            let mut c = 0;
            for i in 0..m.rows {
                let z = p.test(m.get(i, j))?;
                c += usize::from(p.unknown(&z));
            }
            cs.push((c, j));
        }
        cs.sort();
        let m = m.extract(
            &(0..m.rows).collect::<Vec<_>>(),
            &cs.into_iter().map(|(_, j)| j).collect::<Vec<_>>(),
        );
        Ok(self
            .matrix_row_reduce_with(&m, true, false, false, p)?
            .pivots
            .len())
    }
    fn matrix_basis_with<P: super::EliminationPolicy>(
        &self,
        m: &Matrix,
        kind: &str,
        p: &mut P,
    ) -> Result<Vec<Matrix>, P::Error> {
        if kind == "nullspace" {
            let (r, pivots) = self.matrix_rref_with(m, true, p)?;
            return Ok(self.matrix_nullspace_from_rref(&r, &pivots));
        }
        let r = self.matrix_row_reduce_with(m, true, false, false, p)?;
        Ok(if kind == "columnspace" {
            r.pivots
                .into_iter()
                .map(|j| Matrix::new(m.rows, 1, m.col(j)))
                .collect()
        } else {
            (0..r.pivots.len())
                .map(|i| Matrix::new(1, m.cols, r.matrix.row(i).to_vec()))
                .collect()
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ReduceContextInternal {
    fn matrix_nullspace_from_rref(&self, r: &Matrix, pivots: &[usize]) -> Vec<Matrix>;
}

impl ReduceContextInternal for crate::Context {
    fn matrix_nullspace_from_rref(&self, r: &Matrix, pivots: &[usize]) -> Vec<Matrix> {
        (0..r.cols)
            .filter(|j| !pivots.contains(j))
            .map(|j| {
                let mut v = vec![self.zero(); r.cols];
                v[j] = self.one();
                for (i, &k) in pivots.iter().enumerate() {
                    v[k] = self.op_sub(&v[k], r.get(i, j));
                }
                Matrix::new(r.cols, 1, v)
            })
            .collect()
    }
}
