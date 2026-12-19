//! Vectors: `dot`, `cross`, `hat`, `orthogonalize` (Gram-Schmidt) and the
//! `dual` of an antisymmetric tensor (`sympy/matrices/matrixbase.py`,
//! `subspaces.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{MResult, Matrix, MatrixError, stored};
use crate::expr::Expr;

#[cfg(test)]
#[path = "vectors/generic_mapping_tests.rs"]
mod generic_mapping_tests;

pub(super) fn check_scalar_method(e: &Expr, method: &str) -> crate::Result<()> {
    let name = match e.node() {
        crate::Node::Special(crate::Special::True) => Some("BooleanTrue"),
        crate::Node::Special(crate::Special::False) => Some("BooleanFalse"),
        _ => None,
    };
    if let Some(name) = name {
        return Err(crate::Error::Attribute(format!(
            "'{name}' object has no attribute '{method}'"
        )));
    }
    Ok(())
}

/// Which side `dot(b, hermitian=True)` conjugates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conjugate {
    None,
    Left,
    Right,
}

/// `LeviCivita` of integers: the sign of the permutation, 0 for a repeat.
fn levi_civita(idx: &[usize]) -> i64 {
    let mut sign = 1;
    for a in 0..idx.len() {
        for b in a + 1..idx.len() {
            match idx[a].cmp(&idx[b]) {
                std::cmp::Ordering::Equal => return 0,
                std::cmp::Ordering::Greater => sign = -sign,
                std::cmp::Ordering::Less => {}
            }
        }
    }
    sign
}

#[cfg(test)]
#[path = "vectors/storage_transform_tests.rs"]
mod storage_transform_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait VectorsContext {
    /// `M.dot(b, ...)` of two vectors of the same length (the shapes are
    /// checked here, the conversions of `b` by the caller).
    fn matrix_dot(&self, a: &Matrix, b: &Matrix, conj: Conjugate) -> MResult<Expr>;
    /// `M.conjugate()`: the stored entries conjugated.
    fn matrix_conjugate(&self, m: &Matrix) -> Matrix;
    /// Checked public conjugation, including non-Expr Boolean cell errors.
    fn matrix_conjugate_checked(&self, m: &Matrix) -> crate::Result<Matrix>;
    /// Hermitian transpose uses scalar adjoint, not scalar conjugation for
    /// noncommuting entries. Its applyfunc result is a fresh representation.
    fn matrix_adjoint_checked(&self, m: &Matrix) -> crate::Result<Matrix>;
    /// Sparse applyfunc constructs through a dictionary: its truth filter
    /// additionally drops Float(0), unlike dense from_dok construction.
    fn matrix_adjoint_sparse_checked(&self, m: &Matrix) -> crate::Result<Matrix>;
    /// `M.cross(b)` of two vectors of three entries.
    fn matrix_cross(&self, a: &Matrix, b: &Matrix) -> MResult<Matrix>;
    /// `M.hat()` of a 3-vector: the skew-symmetric cross-product matrix.
    fn matrix_hat(&self, m: &Matrix) -> MResult<Matrix>;
    /// `Matrix.orthogonalize(*vecs, normalize, rankcheck)`: the vectors
    /// made orthogonal (orthonormal) by Gram-Schmidt, the dependent ones
    /// dropped (an error with `rankcheck`); row vectors if the first is one.
    fn matrix_orthogonalize(
        &self,
        vecs: &[Matrix],
        normalize: bool,
        rankcheck: bool,
    ) -> MResult<Vec<Matrix>>;
    /// `M.dual()`: `(1/2)*LeviCivita(i, j, k, l)*M[k, l]` summed over `k`
    /// and `l`; zero for a symmetric matrix.
    fn matrix_dual(&self, m: &Matrix) -> MResult<Matrix>;
}

impl VectorsContext for crate::Context {
    fn matrix_dot(&self, a: &Matrix, b: &Matrix, conj: Conjugate) -> MResult<Expr> {
        let shape = |m: &Matrix| format!("({}, {})", m.rows, m.cols);
        if (a.rows != 1 && a.cols != 1) || (b.rows != 1 && b.cols != 1) {
            return Err(MatrixError::Shape(String::new()));
        }
        if a.data.len() != b.data.len() {
            return Err(MatrixError::Shape(format!(
                "Dimensions incorrect for dot product: {}, {}",
                shape(a),
                shape(b)
            )));
        }
        let n = a.data.len();
        let mut row = Matrix::new(1, n, a.data.clone());
        let mut col = Matrix::new(n, 1, b.data.clone());
        match conj {
            Conjugate::Left => row = self.matrix_conjugate(&row),
            Conjugate::Right => col = self.matrix_conjugate(&col),
            Conjugate::None => {}
        }
        let p = self.matrix_multiply(&row, &col, None);
        Ok(p.data[0].clone())
    }
    fn matrix_conjugate(&self, m: &Matrix) -> Matrix {
        let data = m
            .data
            .iter()
            .map(|x| {
                if !stored(x) {
                    return x.clone();
                }
                // EXRAW compares images with Integer(0), not numeric truth.
                // In particular Float(0.0) remains a stored Float.
                self.conjugate_(x)
            })
            .collect();
        Matrix::new(m.rows, m.cols, data)
    }
    fn matrix_conjugate_checked(&self, m: &Matrix) -> crate::Result<Matrix> {
        for (_, e) in m.stored_items() {
            check_scalar_method(e, "conjugate")?;
        }
        Ok(self.matrix_conjugate(m))
    }
    fn matrix_adjoint_checked(&self, m: &Matrix) -> crate::Result<Matrix> {
        m.transpose().applyfunc(self, |e| {
            check_scalar_method(e, "adjoint")?;
            self.func(crate::Func::Adjoint, std::slice::from_ref(e))
        })
    }
    fn matrix_adjoint_sparse_checked(&self, m: &Matrix) -> crate::Result<Matrix> {
        let mut result = self.matrix_adjoint_checked(m)?;
        for e in &mut result.data {
            if super::falsy(e) {
                *e = self.zero();
            }
        }
        Ok(result)
    }
    fn matrix_cross(&self, a: &Matrix, b: &Matrix) -> MResult<Matrix> {
        if !(a.data.len() == 3 && b.data.len() == 3) {
            return Err(MatrixError::Shape(format!(
                "Dimensions incorrect for cross product: ({}, {}) x ({}, {})",
                a.rows, a.cols, b.rows, b.cols
            )));
        }
        let (x, y) = (&a.data, &b.data);
        let term = |i: usize, j: usize| {
            self.op_sub(&self.op_mul(&x[i], &y[j]), &self.op_mul(&x[j], &y[i]))
        };
        Ok(Matrix::new(
            a.rows,
            a.cols,
            vec![term(1, 2), term(2, 0), term(0, 1)],
        ))
    }
    fn matrix_hat(&self, m: &Matrix) -> MResult<Matrix> {
        if (m.rows, m.cols) != (3, 1) {
            return Err(MatrixError::Shape(format!(
                "Dimensions incorrect, expected (3, 1), got ({}, {})",
                m.rows, m.cols
            )));
        }
        let (x, y, z) = (&m.data[0], &m.data[1], &m.data[2]);
        let z0 = self.zero();
        Ok(Matrix::new(
            3,
            3,
            vec![
                z0.clone(),
                self.neg_(z),
                y.clone(),
                z.clone(),
                z0.clone(),
                self.neg_(x),
                self.neg_(y),
                x.clone(),
                z0,
            ],
        ))
    }
    fn matrix_orthogonalize(
        &self,
        vecs: &[Matrix],
        normalize: bool,
        rankcheck: bool,
    ) -> MResult<Vec<Matrix>> {
        let Some(first) = vecs.first() else {
            return Ok(vec![]);
        };
        let all_row_vecs = first.rows == 1;
        let mut m = vecs[0].vec();
        for v in &vecs[1..] {
            let v = v.vec();
            if v.rows != m.rows {
                return Err(MatrixError::Shape(
                    "`self` and `rhs` must have the same number of rows.".into(),
                ));
            }
            m = m.hstack(&v);
        }
        let (q, _) = self.matrix_qr(&m, normalize)?;
        if rankcheck && q.cols < vecs.len() {
            return Err(MatrixError::Value(
                "GramSchmidt: vector set not linearly independent".into(),
            ));
        }
        Ok((0..q.cols)
            .map(|i| {
                let col = Matrix::new(q.rows, 1, q.col(i));
                if all_row_vecs { col.transpose() } else { col }
            })
            .collect())
    }
    fn matrix_dual(&self, m: &Matrix) -> MResult<Matrix> {
        let n = m.rows;
        let mut work = Matrix::zeros(self, n, n);
        if self.matrix_structure(m, super::Structure::Symmetric { simplify: true }) == Some(true) {
            return Ok(work);
        }
        // `M[0, k]` for k < n: past the last column of a tall matrix.
        if n > 1 && m.cols < n {
            return Err(MatrixError::Index(format!(
                "Index out of range: a[{}]",
                m.cols.max(1)
            )));
        }
        let lc = |idx: [usize; 4]| self.int(levi_civita(&idx));
        for i in 1..n {
            for j in 1..n {
                let acum = self.op_sum((1..n).map(|k| self.op_mul(&lc([i, j, 0, k]), m.get(0, k))));
                work.set(j, i, self.neg_(&acum));
                work.set(i, j, acum);
            }
        }
        for l in 1..n {
            let terms = (1..n).flat_map(|a| (1..n).map(move |b| (a, b)));
            let acum = self.op_sum(terms.map(|(a, b)| self.op_mul(&lc([0, l, a, b]), m.get(a, b))));
            let acum = self.op_div(&acum, &self.int(2));
            work.set(0, l, self.neg_(&acum));
            work.set(l, 0, acum);
        }
        Ok(work)
    }
}
