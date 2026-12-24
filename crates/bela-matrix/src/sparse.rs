//! The sparse matrices' own decompositions and triangular solves
//! (`SparseMatrix.liupc`, `row_structure_symbolic_cholesky`, `cholesky`,
//! `LDLdecomposition`, `lower_triangular_solve`, `upper_triangular_solve`,
//! from `sympy/matrices/decompositions.py` and `solvers.py`): they follow
//! the nonzero structure and simplify each entry with `expand_mul`, so
//! their entries (and the definiteness checks on them) differ from the
//! dense versions'. `SparseMatrix.LDLsolve` and `cholesky_solve` use them.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{MResult, Matrix, MatrixError, Structure, intermediate_simp, stored};
use crate::assume::{Fact, ask};
use crate::expr::Expr;

/// The stored entries `(i, j)` of `m`, row by row (`M.row_list()`).
fn row_list(m: &Matrix) -> impl Iterator<Item = (usize, usize, &Expr)> {
    (0..m.rows).flat_map(move |i| {
        (0..m.cols).filter_map(move |j| {
            let v = m.get(i, j);
            stored(v).then_some((i, j, v))
        })
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SparseContext {
    /// `M.liupc()`: the lower-triangular row structure `R` and the
    /// elimination tree `parent` (with `M.rows` as infinity).
    fn matrix_liupc(&self, m: &Matrix) -> (Vec<Vec<usize>>, Vec<usize>);
    /// `M.row_structure_symbolic_cholesky()`: the nonzero columns of each
    /// row of the Cholesky factor.
    fn matrix_row_structure(&self, m: &Matrix) -> Vec<Vec<usize>>;
    /// `_cholesky_sparse(M, hermitian)`.
    fn matrix_cholesky_sparse(&self, m: &Matrix, hermitian: bool) -> MResult<Matrix>;
    /// `_LDLdecomposition_sparse(M, hermitian)`: `(L, D)`.
    fn matrix_ldl_sparse(&self, m: &Matrix, hermitian: bool) -> MResult<(Matrix, Matrix)>;
    /// `_lower_triangular_solve_sparse` (`upper` false) and
    /// `_upper_triangular_solve_sparse`, with their checks: each entry less
    /// the stored entries of its row times the solved ones, over the
    /// diagonal.
    fn matrix_triangular_solve_sparse(
        &self,
        m: &Matrix,
        rhs: &Matrix,
        upper: bool,
    ) -> MResult<Matrix>;
    /// `SparseMatrix.cholesky_solve(rhs)`.
    fn matrix_cholesky_solve_sparse(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix>;
    /// `SparseMatrix.LDLsolve(rhs)`.
    fn matrix_ldl_solve_sparse(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix>;
}

impl SparseContext for crate::Context {
    fn matrix_liupc(&self, m: &Matrix) -> (Vec<Vec<usize>>, Vec<usize>) {
        let mut r: Vec<Vec<usize>> = vec![Vec::new(); m.rows];
        for (i, j, _) in row_list(m) {
            if j <= i {
                r[i].push(j);
            }
        }
        let inf = r.len();
        let mut parent = vec![inf; m.rows];
        let mut virt = vec![inf; m.rows];
        for (row, cols) in r.iter().enumerate() {
            // R[r][:-1]
            for &c0 in cols.iter().take(cols.len().saturating_sub(1)) {
                let mut c = c0;
                while virt[c] < row {
                    let t = virt[c];
                    virt[c] = row;
                    c = t;
                }
                if virt[c] == inf {
                    parent[c] = row;
                    virt[c] = row;
                }
            }
        }
        (r, parent)
    }
    fn matrix_row_structure(&self, m: &Matrix) -> Vec<Vec<usize>> {
        let (r, parent) = self.matrix_liupc(m);
        let inf = r.len();
        let mut lrow = r.clone();
        for k in 0..m.rows {
            for &j0 in &r[k] {
                let mut j = j0;
                while j != inf && j != k {
                    lrow[k].push(j);
                    j = parent[j];
                }
            }
            lrow[k].sort_unstable();
            lrow[k].dedup();
        }
        lrow
    }
    fn matrix_cholesky_sparse(&self, m: &Matrix, hermitian: bool) -> MResult<Matrix> {
        self.check_hermitian_or_symmetric(m, hermitian)?;
        let rs = self.matrix_row_structure(m);
        let mut zeros = super::decompose::ZeroPivots::new(self, m.rows, hermitian);
        let mut c = Matrix::zeros(self, m.rows, m.rows);
        for i in 0..rs.len() {
            for &j in &rs[i] {
                if i != j {
                    c.setitem(self, i, j, m.get(i, j).clone());
                    let mut summ = self.zero();
                    'p1: for &p1 in &rs[i] {
                        if p1 >= j {
                            break;
                        }
                        // Python's for/else: the outer loop stops when the
                        // inner one runs to the end
                        for &p2 in &rs[j] {
                            if p2 >= j {
                                continue 'p1;
                            }
                            if p1 == p2 {
                                let t = self.sparse_conj_mul(c.get(i, p1), c.get(j, p1), hermitian);
                                summ = self.op_add(&summ, &t);
                            }
                        }
                        break;
                    }
                    let pivot = c.get(j, j);
                    let residual = self.op_sub(c.get(i, j), &summ);
                    let v = if zeros.is_free(j, pivot, &residual)? {
                        self.zero()
                    } else {
                        self.op_div(&residual, pivot)
                    };
                    let v = self.sparse_simp(&v);
                    c.setitem(self, i, j, v);
                } else {
                    c.setitem(self, j, j, m.get(j, j).clone());
                    let mut summ = self.zero();
                    for &k in &rs[j] {
                        if k >= j {
                            break;
                        }
                        let t = if hermitian {
                            self.op_mul(c.get(j, k), &self.conjugate_(c.get(j, k)))
                        } else {
                            self.pow_(c.get(j, k), &self.int(2))
                        };
                        summ = self.op_add(&summ, &t);
                    }
                    let cjj2 = self.sparse_simp(&self.op_sub(c.get(j, j), &summ));
                    if hermitian && ask(&cjj2, Fact::Positive) == Some(false) {
                        return Err(MatrixError::NonPositiveDefinite(
                            "Matrix must be positive-definite".into(),
                        ));
                    }
                    let v = self.mat_sqrt(&cjj2);
                    c.setitem(self, j, j, v);
                }
            }
        }
        Ok(c)
    }
    fn matrix_ldl_sparse(&self, m: &Matrix, hermitian: bool) -> MResult<(Matrix, Matrix)> {
        self.check_hermitian_or_symmetric(m, hermitian)?;
        let rs = self.matrix_row_structure(m);
        let mut l = Matrix::eye(self, m.rows);
        let mut zeros = super::decompose::ZeroPivots::new(self, m.rows, hermitian);
        let mut d = Matrix::zeros(self, m.rows, m.cols);
        for i in 0..rs.len() {
            for &j in &rs[i] {
                if i != j {
                    l.setitem(self, i, j, m.get(i, j).clone());
                    let mut summ = self.zero();
                    for &p1 in &rs[i] {
                        if p1 >= j {
                            break;
                        }
                        for &p2 in &rs[j] {
                            if p2 >= j {
                                break;
                            }
                            if p1 == p2 {
                                let t = self.sparse_conj_mul(l.get(i, p1), l.get(j, p1), hermitian);
                                let t = self.op_mul(&t, d.get(p1, p1));
                                summ = self.op_add(&summ, &t);
                            }
                        }
                    }
                    let pivot = d.get(j, j);
                    let residual = self.op_sub(l.get(i, j), &summ);
                    let v = if zeros.is_free(j, pivot, &residual)? {
                        self.zero()
                    } else {
                        self.op_div(&residual, pivot)
                    };
                    let v = self.sparse_simp(&v);
                    l.setitem(self, i, j, v);
                } else {
                    d.setitem(self, i, i, m.get(i, i).clone());
                    let mut summ = self.zero();
                    for &k in &rs[i] {
                        if k >= i {
                            break;
                        }
                        let t = if hermitian {
                            self.op_mul(l.get(i, k), &self.conjugate_(l.get(i, k)))
                        } else {
                            self.pow_(l.get(i, k), &self.int(2))
                        };
                        let t = self.op_mul(&t, d.get(k, k));
                        summ = self.op_add(&summ, &t);
                    }
                    let v = self.sparse_simp(&self.op_sub(d.get(i, i), &summ));
                    d.setitem(self, i, i, v);
                    if hermitian && ask(d.get(i, i), Fact::Positive) == Some(false) {
                        return Err(MatrixError::NonPositiveDefinite(
                            "Matrix must be positive-definite".into(),
                        ));
                    }
                }
            }
        }
        Ok((l, d))
    }
    fn matrix_triangular_solve_sparse(
        &self,
        m: &Matrix,
        rhs: &Matrix,
        upper: bool,
    ) -> MResult<Matrix> {
        if !m.is_square() {
            return Err(MatrixError::NonSquare("Matrix must be square.".into()));
        }
        if rhs.rows != m.rows {
            let msg = if upper {
                "Matrix size mismatch."
            } else {
                "Matrices size mismatch."
            };
            return Err(MatrixError::Shape(msg.into()));
        }
        if upper {
            if self.matrix_structure(m, Structure::Upper) != Some(true) {
                return Err(MatrixError::Type("Matrix is not upper triangular.".into()));
            }
        } else if self.matrix_structure(m, Structure::Lower) != Some(true) {
            return Err(MatrixError::Value(
                "Matrix must be lower triangular.".into(),
            ));
        }
        let mut rows: Vec<Vec<(usize, Expr)>> = vec![Vec::new(); m.rows];
        for (i, j, v) in row_list(m) {
            if (upper && i < j) || (!upper && i > j) {
                rows[i].push((j, v.clone()));
            }
        }
        if rhs.cols != 0 {
            for i in 0..m.rows {
                if self.vanishes_for_certain(m.get(i, i))? {
                    return Err(MatrixError::NonInvertible(
                        "Matrix det == 0; not invertible.".into(),
                    ));
                }
            }
        }
        let mut x = rhs.clone();
        for j in 0..rhs.cols {
            let order: Vec<usize> = if upper {
                (0..rhs.rows).rev().collect()
            } else {
                (0..rhs.rows).collect()
            };
            for i in order {
                let terms: Vec<&(usize, Expr)> = if upper {
                    rows[i].iter().rev().collect()
                } else {
                    rows[i].iter().collect()
                };
                for (u, v) in terms {
                    let e = self.op_sub(x.get(i, j), &self.op_mul(v, x.get(*u, j)));
                    x.setitem(self, i, j, e);
                }
                let e = self.op_div(x.get(i, j), m.get(i, i));
                let e = if intermediate_simp(false, None) {
                    self.dotprodsimp(&e)
                } else {
                    e
                };
                x.setitem(self, i, j, e);
            }
        }
        Ok(x)
    }
    fn matrix_cholesky_solve_sparse(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix> {
        let (m, rhs, hermitian) = self.hermitian_reform(m, rhs)?;
        let l = self.matrix_cholesky_sparse(&m, hermitian)?;
        let y = self.matrix_triangular_solve_sparse(&l, &rhs, false)?;
        let lt = if hermitian {
            self.mat_h(&l)?
        } else {
            self.mat_t(&l)
        };
        self.matrix_triangular_solve_sparse(&lt, &y, true)
    }
    fn matrix_ldl_solve_sparse(&self, m: &Matrix, rhs: &Matrix) -> MResult<Matrix> {
        let (m, rhs, hermitian) = self.hermitian_reform(m, rhs)?;
        let (l, d) = self.matrix_ldl_sparse(&m, hermitian)?;
        let y = self.matrix_triangular_solve_sparse(&l, &rhs, false)?;
        let z = self.matrix_diagonal_solve_checked(&d, &y)?;
        let lt = if hermitian {
            self.mat_h(&l)?
        } else {
            self.mat_t(&l)
        };
        self.matrix_triangular_solve_sparse(&lt, &z, true)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SparseContextInternal {
    /// `_get_intermediate_simp(expand_mul, expand_mul)`: `dotprodsimp`
    /// when it is turned on, else `expand_mul`.
    fn sparse_simp(&self, e: &Expr) -> Expr;
    /// `x*y.conjugate()` (hermitian) or `x*y`.
    fn sparse_conj_mul(&self, x: &Expr, y: &Expr, hermitian: bool) -> Expr;
}

impl SparseContextInternal for crate::Context {
    fn sparse_simp(&self, e: &Expr) -> Expr {
        if super::dotprodsimp_state() == Some(true) {
            self.dotprodsimp(e)
        } else {
            self.expand_mul_deep(e)
        }
    }
    fn sparse_conj_mul(&self, x: &Expr, y: &Expr, hermitian: bool) -> Expr {
        if hermitian {
            self.op_mul(x, &self.conjugate_(y))
        } else {
            self.op_mul(x, y)
        }
    }
}
