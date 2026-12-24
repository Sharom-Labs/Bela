//! Householder reductions: `bidiagonalize`, `bidiagonal_decomposition`
//! (`sympy/matrices/eigen.py`) and `upper_hessenberg_decomposition`
//! (`decompositions.py`), with SymPy's matrix arithmetic step by step.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{MResult, Matrix, MatrixError};
use crate::error::Error;
use crate::expr::{Expr, Func};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HouseholderContext {
    /// `M.bidiagonalize(upper)`.
    fn matrix_bidiagonalize(&self, m: &Matrix, upper: bool) -> MResult<Matrix>;
    /// `M.bidiagonal_decomposition(upper)`: `(U, B, V)`.
    fn matrix_bidiagonal_decomposition(
        &self,
        m: &Matrix,
        upper: bool,
    ) -> MResult<(Matrix, Matrix, Matrix)>;
    /// `A.upper_hessenberg_decomposition()`: `(H, P)` with `H` upper
    /// Hessenberg and `P` unitary, `A = P*H*P.H`.
    fn matrix_upper_hessenberg_decomposition(&self, m: &Matrix) -> MResult<(Matrix, Matrix)>;
}

impl HouseholderContext for crate::Context {
    fn matrix_bidiagonalize(&self, m: &Matrix, upper: bool) -> MResult<Matrix> {
        if upper {
            return Ok(self.bidiag_hholder(m, false)?.1);
        }
        let a = self.bidiag_hholder(&self.mat_h(m)?, false)?.1;
        self.mat_h(&a)
    }
    fn matrix_bidiagonal_decomposition(
        &self,
        m: &Matrix,
        upper: bool,
    ) -> MResult<(Matrix, Matrix, Matrix)> {
        if upper {
            let (u, a, v) = self.bidiag_hholder(m, true)?;
            return Ok((u.expect("transforms"), a, v.expect("transforms")));
        }
        let (u, a, v) = self.bidiag_hholder(&self.mat_h(m)?, true)?;
        Ok((
            self.mat_h(&v.expect("transforms"))?,
            self.mat_h(&a)?,
            self.mat_h(&u.expect("transforms"))?,
        ))
    }
    fn matrix_upper_hessenberg_decomposition(&self, m: &Matrix) -> MResult<(Matrix, Matrix)> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare("Matrix must be square.".into()));
        }
        let n = m.cols;
        let mut p = Matrix::eye(self, n);
        let mut h = m.clone();
        for j in 0..n.saturating_sub(2) {
            let mut u = h.block(j + 1, n, j, j + 1);
            let rest = u.block(1, u.rows, 0, 1);
            if self.matrix_structure(&rest, super::Structure::ZeroMatrix) == Some(true) {
                continue;
            }
            let u0 = u.data[0].clone();
            let s = self.func_(Func::Sign, vec![u0.clone()]);
            let norm = self.hh_norm(&u)?;
            if self.vanishes_for_certain(&norm)? {
                continue;
            }
            // `sign(u[0]) != 0` compares structurally.
            let new0 = if s != self.zero() {
                self.op_add(&u0, &self.op_mul(&s, &norm))
            } else {
                self.op_add(&u0, &norm)
            };
            u.setitem(self, 0, 0, new0);
            let v = self.mat_over(&u, &self.hh_norm(&u)?)?;
            let two_v = self.hh_smul(&self.int(2), &v);
            let vh = self.mat_h(&v)?;
            let lower = h.block(j + 1, n, 0, n);
            let t = self.mat_times(&two_v, &self.mat_times(&vh, &lower)?)?;
            h.set_block(self, j + 1, 0, &self.mat_minus(&lower, &t));
            let right = h.block(0, n, j + 1, n);
            let t = self.mat_times(&self.mat_times(&right, &two_v)?, &vh)?;
            h.set_block(self, 0, j + 1, &self.mat_minus(&right, &t));
            let pr = p.block(0, n, j + 1, n);
            let t = self.mat_times(&self.mat_times(&pr, &two_v)?, &vh)?;
            p.set_block(self, 0, j + 1, &self.mat_minus(&pr, &t));
        }
        Ok((h, p))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HouseholderContextInternal {
    /// `s*M` (each stored entry `s*x`).
    fn hh_smul(&self, s: &Expr, m: &Matrix) -> Matrix;
    /// `x.norm()` of a vector.
    fn hh_norm(&self, x: &Matrix) -> MResult<Expr>;
    /// `_householder_vector(x)`: the Householder vector of the column `x`
    /// (normalized to a leading 1) and its `beta`.
    fn householder_vector(&self, x: &Matrix) -> MResult<(Matrix, Expr)>;
    /// `eye(k) - bet*v*v.H`.
    fn householder_matrix(&self, k: usize, v: &Matrix, bet: &Expr) -> MResult<Matrix>;
    /// `_bidiagonal_decmp_hholder(M)` (`U, A, V`), or `_eval_bidiag_hholder`
    /// (`A` alone) without `transforms`.
    fn bidiag_hholder(
        &self,
        m: &Matrix,
        transforms: bool,
    ) -> MResult<(Option<Matrix>, Matrix, Option<Matrix>)>;
}

impl HouseholderContextInternal for crate::Context {
    fn hh_smul(&self, s: &Expr, m: &Matrix) -> Matrix {
        self.matrix_scalar_mul(m, s, true)
    }
    fn hh_norm(&self, x: &Matrix) -> MResult<Expr> {
        self.matrix_norm(x, None)
    }
    fn householder_vector(&self, x: &Matrix) -> MResult<(Matrix, Expr)> {
        if x.cols != 1 {
            return Err(MatrixError::Value("Input must be a column matrix".into()));
        }
        let mut v = x.clone();
        let mut v_plus = x.clone();
        let mut v_minus = x.clone();
        let x0 = x.get(0, 0).clone();
        // The sign of a zero is free.
        let q = if self.vanishes_for_certain(&x0)? {
            self.one()
        } else {
            self.op_div(&x0, &self.func_(Func::Abs, vec![x0.clone()]))
        };
        let norm_x = self.hh_norm(x)?;
        let qn = self.op_mul(&q, &norm_x);
        v_plus.setitem(self, 0, 0, self.op_add(&x0, &qn));
        v_minus.setitem(self, 0, 0, self.op_sub(&x0, &qn));
        let bet;
        if self.vanishes_for_certain(&self.hh_norm(&x.block(1, x.rows, 0, 1))?)? {
            bet = self.zero();
            v.setitem(self, 0, 0, self.one());
        } else {
            let le = self.is_le(&self.hh_norm(&v_plus)?, &self.hh_norm(&v_minus)?);
            v = match le {
                Some(true) => v_plus,
                Some(false) => v_minus,
                None => {
                    return Err(
                        Error::Type("cannot determine truth value of Relational".into()).into(),
                    );
                }
            };
            let v0 = v.data[0].clone();
            v = self.mat_over(&v, &v0)?;
            let n = self.hh_norm(&v)?;
            bet = self.op_div(&self.int(2), &self.pow_(&n, &self.int(2)));
        }
        Ok((v, bet))
    }
    fn householder_matrix(&self, k: usize, v: &Matrix, bet: &Expr) -> MResult<Matrix> {
        let bv = self.hh_smul(bet, v);
        let p = self.mat_times(&bv, &self.mat_h(v)?)?;
        Ok(self.mat_minus(&Matrix::eye(self, k), &p))
    }
    fn bidiag_hholder(
        &self,
        m: &Matrix,
        transforms: bool,
    ) -> MResult<(Option<Matrix>, Matrix, Option<Matrix>)> {
        let (rows, cols) = (m.rows, m.cols);
        let mut a = m.clone();
        let (mut u, mut vm) = (Matrix::eye(self, rows), Matrix::eye(self, cols));
        for i in 0..rows.min(cols) {
            let (v, bet) = self.householder_vector(&a.block(i, rows, i, i + 1))?;
            let hh = self.householder_matrix(rows - i, &v, &bet)?;
            let blk = self.mat_times(&hh, &a.block(i, rows, i, cols))?;
            a.set_block(self, i, i, &blk);
            if transforms {
                let mut temp = Matrix::eye(self, rows);
                temp.set_block(self, i, i, &hh);
                u = self.mat_times(&u, &temp)?;
            }
            if i + 1 + 2 <= cols {
                let row = self.mat_t(&a.block(i, i + 1, i + 1, cols));
                let (v, bet) = self.householder_vector(&row)?;
                let hh = self.householder_matrix(cols - i - 1, &v, &bet)?;
                let blk = self.mat_times(&a.block(i, rows, i + 1, cols), &hh)?;
                a.set_block(self, i, i + 1, &blk);
                if transforms {
                    let mut temp = Matrix::eye(self, cols);
                    temp.set_block(self, i + 1, i + 1, &hh);
                    vm = self.mat_times(&temp, &vm)?;
                }
            }
        }
        Ok(if transforms {
            (Some(u), a, Some(vm))
        } else {
            (None, a, None)
        })
    }
}
