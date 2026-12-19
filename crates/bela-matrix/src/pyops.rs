//! The matrix operations as SymPy's Python operators perform them, for
//! the algorithms ported from Python code: `a - b` is `a + (-b)`, `s*M`
//! and `M*s` multiply the stored entries on the given side, `M/s` is
//! `M*(1/s)`, `M.H` the transpose of the entries' adjoints, and slice
//! assignment stores a falsy entry as zero.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{MResult, Matrix, MatrixError, dotprodsimp_state};
use crate::expr::Expr;

fn shape(m: &Matrix) -> String {
    format!("({}, {})", m.rows, m.cols)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PyopsContext {
    /// `M / s`, including reflected-operator priority.
    fn mat_over(&self, m: &Matrix, s: &Expr) -> MResult<Matrix>;
}

impl PyopsContext for crate::Context {
    fn mat_over(&self, m: &Matrix, s: &Expr) -> MResult<Matrix> {
        self.mat_over_named(m, s, "MutableDenseMatrix", "/")
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PyopsContextInternal {
    /// `a - b`.
    fn mat_minus(&self, a: &Matrix, b: &Matrix) -> Matrix;
    /// Matrix division with the source work-container/operator metadata.
    fn mat_over_named(
        &self,
        m: &Matrix,
        s: &Expr,
        matrix_class: &str,
        operator: &str,
    ) -> MResult<Matrix>;
    /// `a*b` of matrices (`multiply`, with its shape check).
    fn mat_times(&self, a: &Matrix, b: &Matrix) -> MResult<Matrix>;
    /// `M.T`.
    fn mat_t(&self, m: &Matrix) -> Matrix;
    /// `M.H`: the transpose with each entry's `adjoint()`.
    fn mat_h(&self, m: &Matrix) -> MResult<Matrix>;
    /// The `dps` of SymPy's QR routines: `dotprodsimp` when it is on
    /// globally, else `expand_mul`.
    fn mat_dps(&self, e: &Expr) -> Expr;
    /// `dps` of each entry.
    fn mat_dps_all(&self, m: &Matrix) -> Matrix;
}

impl PyopsContextInternal for crate::Context {
    fn mat_minus(&self, a: &Matrix, b: &Matrix) -> Matrix {
        self.matrix_add(a, &self.matrix_neg(b))
    }
    fn mat_over_named(
        &self,
        m: &Matrix,
        s: &Expr,
        matrix_class: &str,
        operator: &str,
    ) -> MResult<Matrix> {
        // Bounds' higher-priority __rtruediv__ returns NotImplemented for
        // matrices. Do not bypass it by distributing their reciprocal.
        if bela_core::calculus::accumbounds::is_accum(s) {
            return Err(MatrixError::Type(format!(
                "unsupported operand type(s) for {operator}: '{matrix_class}' and '{}'",
                crate::order::class_name(s)
            )));
        }
        Ok(self.matrix_scalar_mul(m, &self.op_div(&self.one(), s), false))
    }
    fn mat_times(&self, a: &Matrix, b: &Matrix) -> MResult<Matrix> {
        if a.cols != b.rows {
            return Err(MatrixError::Shape(format!(
                "Matrix size mismatch: {} * {}.",
                shape(a),
                shape(b)
            )));
        }
        Ok(self.matrix_multiply(a, b, None))
    }
    fn mat_t(&self, m: &Matrix) -> Matrix {
        let data = (0..m.cols)
            .flat_map(|j| (0..m.rows).map(move |i| (i, j)))
            .map(|(i, j)| m.get(i, j).clone())
            .collect();
        Matrix::new(m.cols, m.rows, data)
    }
    fn mat_h(&self, m: &Matrix) -> MResult<Matrix> {
        let mut t = self.mat_t(m);
        for x in &mut t.data {
            *x = self.func_(crate::Func::Adjoint, vec![x.clone()]);
        }
        Ok(t)
    }
    fn mat_dps(&self, e: &Expr) -> Expr {
        if dotprodsimp_state() == Some(true) {
            self.dotprodsimp(e)
        } else {
            self.expand_mul_deep(e)
        }
    }
    fn mat_dps_all(&self, m: &Matrix) -> Matrix {
        Matrix::new(
            m.rows,
            m.cols,
            m.data.iter().map(|e| self.mat_dps(e)).collect(),
        )
    }
}
