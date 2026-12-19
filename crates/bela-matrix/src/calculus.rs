//! The module-level matrix builders of `sympy.matrices.dense`: the
//! Hessian, the Wronskian and Casoratian determinants and the Givens
//! rotations.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{DetMethod, MResult, Matrix, MatrixError};
use crate::expr::{Expr, Func};

/// The length of a row or column of shape `(rows, cols)`.
fn vector_length((rows, cols): (usize, usize)) -> Option<usize> {
    if rows == 1 {
        Some(cols)
    } else if cols == 1 {
        Some(rows)
    } else {
        None
    }
}

/// The shape `(m, n)` of `F.jacobian(X)` for `F` and `X` of shapes `f` and
/// `x`, each a row or a column (else SymPy's `TypeError`).
pub fn jacobian_shape(f: (usize, usize), x: (usize, usize)) -> MResult<(usize, usize)> {
    let m = vector_length(f)
        .ok_or_else(|| MatrixError::Type("``self`` must be a row or a column matrix".into()))?;
    let n = vector_length(x)
        .ok_or_else(|| MatrixError::Type("X must be a row or a column matrix".into()))?;
    Ok((m, n))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CalculusContext {
    /// `MatrixBase.jacobian(X)` (`X` already a matrix): `f` and `x` each a
    /// row or a column (else SymPy's `TypeError`), entry `(j, i)` of the
    /// result `f[j].diff(x[i])`. The entries are differentiated in one
    /// scope ([`Context::diff_each_by_each`]), sharing the work on their
    /// common parts; after an error they are redone one by one in SymPy's
    /// row-major order, so the first failing entry's error is raised.
    fn matrix_jacobian(&self, f: &Matrix, x: &Matrix) -> MResult<Matrix>;
    /// `hessian(f, varlist, constraints)` (the arguments checked).
    fn matrix_hessian(&self, f: &Expr, vars: &[Expr], constraints: &[Expr]) -> MResult<Matrix>;
    /// `wronskian(functions, var, method)`.
    fn matrix_wronskian(&self, fs: &[Expr], var: &Expr, method: DetMethod) -> MResult<Expr>;
    /// `casoratian(seqs, n, zero)`.
    fn matrix_casoratian(&self, seqs: &[Expr], n: &Expr, zero: bool) -> MResult<Expr>;
    /// `rot_givens(i, j, theta, dim)` (the arguments checked).
    fn matrix_rot_givens(&self, i: usize, j: usize, theta: &Expr, dim: usize) -> MResult<Matrix>;
}

impl CalculusContext for crate::Context {
    fn matrix_jacobian(&self, f: &Matrix, x: &Matrix) -> MResult<Matrix> {
        let (m, n) = jacobian_shape((f.rows, f.cols), (x.rows, x.cols))?;
        // The columns on the pool when there is enough work; after any
        // failure the serial code below runs from the start.
        let par = if crate::par::may_run(n)
            && crate::par::size_at_least(&f.data, crate::par::CHEAP_MIN_NODES / n.max(1))
        {
            crate::par::try_map(
                &x.data,
                || f.data.iter().chain(&x.data).any(Expr::needs_host),
                |v| self.diff_each(&f.data, v).ok(),
            )?
        } else {
            None
        };
        let cols: crate::Result<Vec<Vec<Expr>>> = match par {
            Some(cols) => Ok(cols),
            None => self.diff_each_by_each(&f.data, &x.data),
        };
        let data = match cols {
            Ok(cols) => (0..m * n).map(|k| cols[k % n][k / n].clone()).collect(),
            Err(_) => (0..m * n)
                .map(|k| {
                    let e = std::slice::from_ref(&f.data[k / n]);
                    Ok(self.diff_each(e, &x.data[k % n])?.remove(0))
                })
                .collect::<MResult<Vec<_>>>()?,
        };
        Ok(Matrix::new(m, n, data))
    }
    fn matrix_hessian(&self, f: &Expr, vars: &[Expr], constraints: &[Expr]) -> MResult<Matrix> {
        let (m, n) = (constraints.len(), vars.len());
        let size = m + n;
        let mut out = Matrix::zeros(self, size, size);
        for (k, g) in constraints.iter().enumerate() {
            for (i, v) in vars.iter().enumerate() {
                out.setitem(self, k, i + m, self.diff_by(g, v, 1)?);
            }
        }
        for i in 0..n {
            let fi = self.diff_by(f, &vars[i], 1)?;
            for (j, vj) in vars.iter().enumerate().skip(i) {
                out.setitem(self, i + m, j + m, self.diff_by(&fi, vj, 1)?);
            }
        }
        for i in 0..size {
            for j in i + 1..size {
                let v = out.get(i, j).clone();
                out.setitem(self, j, i, v);
            }
        }
        Ok(out)
    }
    fn matrix_wronskian(&self, fs: &[Expr], var: &Expr, method: DetMethod) -> MResult<Expr> {
        let n = fs.len();
        if n == 0 {
            return Ok(self.one());
        }
        let mut data = Vec::with_capacity(n * n);
        for f in fs {
            for j in 0..n {
                data.push(self.diff_by(f, var, j as i64)?);
            }
        }
        self.matrix_det(&Matrix::new(n, n, data), method)
    }
    fn matrix_casoratian(&self, seqs: &[Expr], n: &Expr, zero: bool) -> MResult<Expr> {
        let k = seqs.len();
        let mut data = Vec::with_capacity(k * k);
        for i in 0..k {
            let at = if zero {
                self.integer(i as i64)
            } else {
                self.add_(vec![n.clone(), self.integer(i as i64)])
            };
            for s in seqs {
                data.push(self.subs(s, n, &at)?);
            }
        }
        self.matrix_det(&Matrix::new(k, k, data), DetMethod::Bareiss)
    }
    fn matrix_rot_givens(&self, i: usize, j: usize, theta: &Expr, dim: usize) -> MResult<Matrix> {
        let c = self.func(Func::Cos, std::slice::from_ref(theta))?;
        let s = self.func(Func::Sin, std::slice::from_ref(theta))?;
        let mut m = Matrix::eye(self, dim);
        m.setitem(self, i, i, c.clone());
        m.setitem(self, j, j, c);
        m.setitem(self, i, j, s.clone());
        m.setitem(self, j, i, self.neg_(&s));
        Ok(m)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CalculusContextInternal {
    fn diff_by(&self, f: &Expr, x: &Expr, n: i64) -> MResult<Expr>;
}

impl CalculusContextInternal for crate::Context {
    fn diff_by(&self, f: &Expr, x: &Expr, n: i64) -> MResult<Expr> {
        Ok(self.derivative(f, &[(x.clone(), self.integer(n))], true)?)
    }
}
