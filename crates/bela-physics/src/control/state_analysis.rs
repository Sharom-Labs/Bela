//! `StateSpace` observability and controllability: the Kalman matrices,
//! their column spaces and rank tests.
use crate::matrix_data::Matrix;
use crate::matrix_data::ZeroTest;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};
use bela_matrix::MatrixPow;
use bela_matrix::NativeElimination;
use bela_matrix::prelude::FunctionsContext as _;
use bela_matrix::prelude::ReduceContext as _;
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlStateAnalysisContext {
    /// `ss.observability_matrix()` (`observable = true`: `C`, `C*A`, ...
    /// stacked) or `ss.controllability_matrix()` (`B`, `A*B`, ... joined).
    fn control_ss_kalman_matrix(&self, ss: &Expr, observable: bool) -> Result<Expr>;
    /// Kalman query over live state fields, without reconstructing/revalidating
    /// an unrelated StateSpace object or reading its unused feedthrough matrix.
    fn control_kalman_matrix_of(
        &self,
        a: &Matrix,
        seed: &Matrix,
        observable: bool,
        n: usize,
    ) -> Result<Matrix>;
    /// `ss.observable_subspace()` or `ss.controllable_subspace()`: the
    /// column space of the Kalman matrix.
    fn control_ss_subspace(&self, ss: &Expr, observable: bool) -> Result<Vec<Expr>>;
    /// `ss.is_observable()` or `ss.is_controllable()`: whether the Kalman
    /// matrix has full rank.
    fn control_ss_is_kalman(&self, ss: &Expr, observable: bool) -> Result<bool>;
}

impl ControlStateAnalysisContext for crate::Context {
    fn control_ss_kalman_matrix(&self, ss: &Expr, observable: bool) -> Result<Expr> {
        let [a, b, c, _] = self.control_ss_matrices(ss)?;
        let m = self.control_kalman_matrix_of(
            &a,
            if observable { &c } else { &b },
            observable,
            a.rows,
        )?;
        Ok(bela_core::matrix_node::from_matrix(self, &m))
    }
    fn control_kalman_matrix_of(
        &self,
        a: &Matrix,
        seed: &Matrix,
        observable: bool,
        n: usize,
    ) -> Result<Matrix> {
        let mut out = seed.clone();
        for i in 1..n {
            let p = self.control_matrix_power(a, i)?;
            out = if observable {
                out.col_join(&self.matrix_multiply(seed, &p, None))?
            } else {
                out.row_join(&self.matrix_multiply(&p, seed, None))?
            };
        }
        Ok(out)
    }
    fn control_ss_subspace(&self, ss: &Expr, observable: bool) -> Result<Vec<Expr>> {
        let k = self.control_ss_kalman_matrix(ss, observable)?;
        let k = bela_core::matrix_node::to_matrix(&k)?;
        let mut p = NativeElimination {
            context: self,
            zero: ZeroTest::IsZero,
        };
        Ok(self
            .matrix_basis_with(&k, "columnspace", &mut p)?
            .iter()
            .map(|m| bela_core::matrix_node::from_matrix(self, m))
            .collect())
    }
    fn control_ss_is_kalman(&self, ss: &Expr, observable: bool) -> Result<bool> {
        let k = self.control_ss_kalman_matrix(ss, observable)?;
        let k = bela_core::matrix_node::to_matrix(&k)?;
        let mut p = NativeElimination {
            context: self,
            zero: ZeroTest::IsZero,
        };
        let n = self.control_ss_matrices(ss)?[0].rows;
        Ok(self.matrix_rank_with(&k, &mut p)? == n)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlStateAnalysisContextInternal {
    /// `A**i` of a square matrix.
    fn control_matrix_power(&self, a: &Matrix, i: usize) -> Result<Matrix>;
}

impl ControlStateAnalysisContextInternal for crate::Context {
    fn control_matrix_power(&self, a: &Matrix, i: usize) -> Result<Matrix> {
        match self.matrix_pow_expr(a, &self.int(i as i64), None)? {
            MatrixPow::Matrix(m) => Ok(m),
            MatrixPow::Unevaluated(_) => Err(Error::Unsupported("matrix power".into())),
        }
    }
}
