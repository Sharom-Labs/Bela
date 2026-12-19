//! `TransferFunctionMatrix` methods over its expression matrix
//! (`_expr_mat`): `from_Matrix`, `-tfm`, `transpose`, `simplify`,
//! `eval_frequency`, `elem_poles` and `elem_zeros`.
//! SymPy Development Team, BSD-3-Clause; physics/control/lti.py.
use super::ControlClass as C;
use super::Root;
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Expr, Result};
use bela_core::matrix_node as immutable;
use bela_polytools::options::PolyOpts;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// A `TransferFunctionMatrix` method answered by a new matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TfmOp {
    Neg,
    Transpose,
    /// `simplify()`: `cancel(entry, expand=False)` of each entry.
    Simplify,
    /// `expand()` (no hints): `expand` of each entry.
    Expand,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlTfmOpsContext {
    /// `TransferFunctionMatrix.from_Matrix(matrix, var)` (SymPy's
    /// `_to_TFM`): `TransferFunction.from_rational_expression` of each
    /// entry.
    fn control_tfm_from_rational(&self, matrix: &Expr, var: &Expr) -> Result<Expr>;
    /// `-tfm`, `tfm.transpose()`, `tfm.simplify()` or `tfm.expand()`.
    fn control_tfm_op(&self, tfm: &Expr, op: TfmOp) -> Result<Expr>;
    /// [`Context::control_tfm_op`] of a `TransferFunctionMatrix` with
    /// expression matrix `matrix` (its `_expr_mat`) in `var`.
    fn control_tfm_op_of(&self, matrix: &Expr, var: &Expr, op: TfmOp) -> Result<Expr>;
    /// `tfm.eval_frequency(other)`: `_expr_mat.subs(var, other).expand()`.
    fn control_tfm_eval_frequency(&self, tfm: &Expr, other: &Expr) -> Result<Expr>;
    /// [`Context::control_tfm_eval_frequency`] of the expression matrix
    /// `matrix` in `var`.
    fn control_tfm_eval_frequency_of(
        &self,
        matrix: &Expr,
        var: &Expr,
        other: &Expr,
    ) -> Result<Expr>;
    /// `tfm.elem_poles()` (`zeros` false) or `tfm.elem_zeros()`: the
    /// roots of each entry of `tfm.doit()`, row by row.
    fn control_tfm_elem_roots(&self, tfm: &Expr, zeros: bool) -> Result<Vec<Vec<Vec<Root>>>>;
}

impl ControlTfmOpsContext for crate::Context {
    fn control_tfm_from_rational(&self, matrix: &Expr, var: &Expr) -> Result<Expr> {
        let m = immutable::to_matrix(matrix)?;
        let mut rows = Vec::with_capacity(m.rows);
        for i in 0..m.rows {
            let row = (0..m.cols)
                .map(|j| self.control_tf_from_rational(m.get(i, j), var))
                .collect::<Result<Vec<_>>>()?;
            rows.push(self.tuple_(row));
        }
        self.control_new(C::TransferFunctionMatrix, vec![self.tuple_(rows)])
    }
    fn control_tfm_op(&self, tfm: &Expr, op: TfmOp) -> Result<Expr> {
        let var = self.control_var(tfm)?.clone();
        self.control_tfm_op_of(&self.control_matrix_of(tfm)?, &var, op)
    }
    fn control_tfm_op_of(&self, matrix: &Expr, var: &Expr, op: TfmOp) -> Result<Expr> {
        let m = immutable::to_matrix(matrix)?;
        let m = match op {
            TfmOp::Neg => self.matrix_neg(&m),
            TfmOp::Transpose => m.transpose(),
            TfmOp::Simplify => {
                let opts = PolyOpts {
                    expand: false,
                    ..Default::default()
                };
                let data = m
                    .data
                    .iter()
                    .map(|v| self.cancel_opts(v, &opts))
                    .collect::<Result<Vec<_>>>()?;
                Matrix::new(m.rows, m.cols, data)
            }
            TfmOp::Expand => {
                let data = m
                    .data
                    .iter()
                    .map(|v| self.expand(v))
                    .collect::<Result<Vec<_>>>()?;
                Matrix::new(m.rows, m.cols, data)
            }
        };
        self.control_tfm_from_rational(&immutable::from_matrix(self, &m), var)
    }
    fn control_tfm_eval_frequency(&self, tfm: &Expr, other: &Expr) -> Result<Expr> {
        let var = self.control_var(tfm)?.clone();
        self.control_tfm_eval_frequency_of(&self.control_matrix_of(tfm)?, &var, other)
    }
    fn control_tfm_eval_frequency_of(
        &self,
        matrix: &Expr,
        var: &Expr,
        other: &Expr,
    ) -> Result<Expr> {
        let m = immutable::to_matrix(matrix)?;
        let data = m
            .data
            .iter()
            .map(|v| self.subs(v, var, other))
            .collect::<Result<Vec<_>>>()?;
        let data = data
            .iter()
            .map(|v| self.expand(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(immutable::from_matrix(
            self,
            &Matrix::new(m.rows, m.cols, data),
        ))
    }
    fn control_tfm_elem_roots(&self, tfm: &Expr, zeros: bool) -> Result<Vec<Vec<Vec<Root>>>> {
        let done = self.doit(tfm)?;
        done.args()[0]
            .args()
            .iter()
            .map(|row| {
                row.args()
                    .iter()
                    .map(|el| {
                        if zeros {
                            self.control_tf_zeros(el)
                        } else {
                            self.control_tf_poles(el)
                        }
                    })
                    .collect()
            })
            .collect()
    }
}
