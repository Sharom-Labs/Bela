//! The Cholesky and LDL decompositions and the triangular solves
//! (`sympy/matrices/decompositions.py`, `solvers.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{MResult, Matrix, MatrixError, falsy};
use crate::assume::{Fact, ask};
use crate::expr::Expr;

/// Which of the scalar pivots of a symmetric or Hermitian decomposition are
/// zero.
///
/// A zero pivot in the symmetric (not positive-definite) algorithms leaves
/// its coordinate free if the Schur-complement entry is also zero. Choose zero
/// in that case; if the entry isn't zero, a scalar-pivot factorization in this
/// order cannot proceed. A Hermitian matrix with a zero pivot isn't
/// positive-definite.
pub(super) struct ZeroPivots<'a> {
    context: &'a crate::Context,
    hermitian: bool,
    known: Vec<Option<bool>>,
}

impl<'a> ZeroPivots<'a> {
    pub(super) fn new(context: &'a crate::Context, size: usize, hermitian: bool) -> Self {
        Self {
            context,
            hermitian,
            known: vec![None; size],
        }
    }

    /// Whether the entry below the `j`-th pivot is a free coordinate; if not,
    /// it is `residual` divided by the pivot.
    pub(super) fn is_free(&mut self, j: usize, pivot: &Expr, residual: &Expr) -> MResult<bool> {
        let zero = match (self.known[j], pivot.as_number()) {
            (Some(known), _) => known,
            // The arithmetic of floating-point numbers is as it is.
            (None, Some(n)) => n.is_exact() && n.is_zero(),
            (None, None) => self.context.vanishes_for_certain(pivot)?,
        };
        self.known[j] = Some(zero);
        if !zero {
            return Ok(false);
        }
        if self.hermitian {
            return Err(MatrixError::NonPositiveDefinite(
                "Matrix must be positive-definite".into(),
            ));
        }
        if self.context.vanishes_for_certain(residual)? {
            return Ok(true);
        }
        Err(MatrixError::Value(
            "symmetric decomposition: zero pivot with a nonzero residual".into(),
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DecomposeContext {
    /// `M.cholesky(hermitian)` of a matrix already checked to be square and
    /// Hermitian (or symmetric).
    fn matrix_cholesky(&self, m: &Matrix, hermitian: bool) -> MResult<Matrix>;
    /// `M.LDLdecomposition(hermitian)`: `(L, D)`.
    fn matrix_ldl(&self, m: &Matrix, hermitian: bool) -> MResult<(Matrix, Matrix)>;
    /// `M.lower_triangular_solve(rhs)` (`upper` false) and
    /// `M.upper_triangular_solve(rhs)`, of a matrix already checked to be
    /// square and triangular.
    fn matrix_triangular_solve(&self, m: &Matrix, rhs: &Matrix, upper: bool) -> MResult<Matrix>;
    /// `M.diagonal_solve(rhs)` of a diagonal matrix: `rhs[i, j]/M[i, i]`.
    fn matrix_diagonal_solve(&self, m: &Matrix, rhs: &Matrix) -> Matrix;
    /// SymPy 1.14 `_LUdecompositionFF` (BSD-3-Clause): fraction-free
    /// elimination, preserving the un-cancelled expression protocol.
    fn matrix_lu_ff(&self, m: &Matrix) -> MResult<(Matrix, Matrix, Matrix, Matrix)>;
}

impl DecomposeContext for crate::Context {
    fn matrix_cholesky(&self, m: &Matrix, hermitian: bool) -> MResult<Matrix> {
        let n = m.rows;
        let mut zeros = ZeroPivots::new(self, n, hermitian);
        let mut l = Matrix::zeros(self, n, n);
        for i in 0..n {
            for j in 0..i {
                let s = self.op_sum((0..j).map(|k| {
                    let ljk = l.get(j, k);
                    let ljk = if hermitian {
                        self.conjugate_(ljk)
                    } else {
                        ljk.clone()
                    };
                    self.op_mul(l.get(i, k), &ljk)
                }));
                let pivot = l.get(j, j);
                let residual = self.op_sub(m.get(i, j), &s);
                let v = if zeros.is_free(j, pivot, &residual)? {
                    self.zero()
                } else {
                    self.op_mul(&self.mat_recip(pivot), &residual)
                };
                l.setitem(self, i, j, v);
            }
            let s = self.op_sum((0..i).map(|k| {
                if hermitian {
                    self.op_mul(l.get(i, k), &self.conjugate_(l.get(i, k)))
                } else {
                    self.pow_(l.get(i, k), &self.int(2))
                }
            }));
            let lii2 = self.op_sub(m.get(i, i), &s);
            if hermitian && ask(&lii2, Fact::Positive) == Some(false) {
                return Err(MatrixError::NonPositiveDefinite(
                    "Matrix must be positive-definite".into(),
                ));
            }
            let v = self.mat_sqrt(&lii2);
            l.setitem(self, i, i, v);
        }
        Ok(l)
    }
    fn matrix_ldl(&self, m: &Matrix, hermitian: bool) -> MResult<(Matrix, Matrix)> {
        let n = m.rows;
        let mut zeros = ZeroPivots::new(self, n, hermitian);
        let mut d = Matrix::zeros(self, n, n);
        let mut l = Matrix::eye(self, n);
        let conj = |e: &Expr| {
            if hermitian {
                self.conjugate_(e)
            } else {
                e.clone()
            }
        };
        for i in 0..n {
            for j in 0..i {
                let s = self.op_sum((0..j).map(|k| {
                    let p = self.op_mul(l.get(i, k), &conj(l.get(j, k)));
                    self.op_mul(&p, d.get(k, k))
                }));
                let pivot = d.get(j, j);
                let residual = self.op_sub(m.get(i, j), &s);
                let v = if zeros.is_free(j, pivot, &residual)? {
                    self.zero()
                } else {
                    self.op_mul(&self.mat_recip(pivot), &residual)
                };
                l.setitem(self, i, j, v);
            }
            let s = self.op_sum((0..i).map(|k| {
                let p = if hermitian {
                    self.op_mul(l.get(i, k), &self.conjugate_(l.get(i, k)))
                } else {
                    self.pow_(l.get(i, k), &self.int(2))
                };
                self.op_mul(&p, d.get(k, k))
            }));
            let v = self.op_sub(m.get(i, i), &s);
            d.setitem(self, i, i, v);
            if hermitian && ask(d.get(i, i), Fact::Positive) == Some(false) {
                return Err(MatrixError::NonPositiveDefinite(
                    "Matrix must be positive-definite".into(),
                ));
            }
        }
        Ok((l, d))
    }
    fn matrix_triangular_solve(&self, m: &Matrix, rhs: &Matrix, upper: bool) -> MResult<Matrix> {
        let n = m.rows;
        let mut x = Matrix::zeros(self, n, rhs.cols);
        for j in 0..rhs.cols {
            let order: Vec<usize> = if upper {
                (0..n).rev().collect()
            } else {
                (0..n).collect()
            };
            for i in order {
                if falsy(m.get(i, i)) || j == 0 && self.vanishes_for_certain(m.get(i, i))? {
                    let msg = "Matrix must be non-singular.".to_string();
                    return Err(if upper {
                        MatrixError::Value(msg)
                    } else {
                        MatrixError::Type(msg)
                    });
                }
                let ks: Vec<usize> = if upper {
                    (i + 1..n).collect()
                } else {
                    (0..i).collect()
                };
                let s = self.op_sum(
                    ks.into_iter()
                        .map(|k| self.op_mul(m.get(i, k), x.get(k, j))),
                );
                let v = self.op_div(&self.op_sub(rhs.get(i, j), &s), m.get(i, i));
                let v = self.isimp_off(&v);
                x.setitem(self, i, j, v);
            }
        }
        Ok(x)
    }
    fn matrix_diagonal_solve(&self, m: &Matrix, rhs: &Matrix) -> Matrix {
        let data = (0..rhs.rows)
            .flat_map(|i| (0..rhs.cols).map(move |j| (i, j)))
            .map(|(i, j)| self.op_div(rhs.get(i, j), m.get(i, i)))
            .collect();
        Matrix::new(rhs.rows, rhs.cols, data)
    }
    fn matrix_lu_ff(&self, m: &Matrix) -> MResult<(Matrix, Matrix, Matrix, Matrix)> {
        let n = m.rows;
        if n == 0 {
            return Err(MatrixError::Index("Index out of range: a[-1]".into()));
        }
        let mut u = m.clone();
        let mut l = Matrix::eye(self, n);
        let mut p = l.clone();
        let mut d = Matrix::zeros(self, n, n);
        let mut old = self.one();
        for k in 0..n - 1 {
            if k >= m.cols {
                return Err(MatrixError::Index(format!("Index out of range: a[{k}]")));
            }
            let mut open = false;
            let mut pivot_row = None;
            for i in k..n {
                match self.vanishes(u.get(i, k))? {
                    Some(false) => {
                        pivot_row = Some(i);
                        break;
                    }
                    Some(true) => {}
                    None => open = true,
                }
            }
            let Some(r) = pivot_row else {
                return Err(if open {
                    crate::Context::undecided_divisor().into()
                } else {
                    MatrixError::Value("Matrix is not full rank".into())
                });
            };
            if r != k {
                for j in k..m.cols {
                    let (a, b) = (u.get(k, j).clone(), u.get(r, j).clone());
                    u.setitem(self, k, j, b);
                    u.setitem(self, r, j, a);
                }
                for j in 0..k {
                    l.data.swap(k * n + j, r * n + j);
                }
                for j in 0..n {
                    p.data.swap(k * n + j, r * n + j);
                }
            }
            let pivot = u.get(k, k).clone();
            l.setitem(self, k, k, pivot.clone());
            d.setitem(self, k, k, self.op_mul(&old, &pivot));
            for i in k + 1..n {
                let v = u.get(i, k).clone();
                l.setitem(self, i, k, v.clone());
                for j in k + 1..m.cols {
                    let e = self.op_div(
                        &self.op_sub(
                            &self.op_mul(&pivot, u.get(i, j)),
                            &self.op_mul(u.get(k, j), &v),
                        ),
                        &old,
                    );
                    u.setitem(self, i, j, e);
                }
                u.set(i, k, self.zero());
            }
            old = pivot;
        }
        d.setitem(self, n - 1, n - 1, old);
        Ok((p, l, d, u))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DecomposeContextInternal {
    fn mat_sqrt(&self, e: &Expr) -> Expr;
    /// `1/x`.
    fn mat_recip(&self, x: &Expr) -> Expr;
}

impl DecomposeContextInternal for crate::Context {
    fn mat_sqrt(&self, e: &Expr) -> Expr {
        self.pow_(e, &self.rat(1.into(), 2.into()))
    }
    fn mat_recip(&self, x: &Expr) -> Expr {
        self.op_div(&self.one(), x)
    }
}
