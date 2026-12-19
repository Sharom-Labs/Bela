//! The control classes' `_eval_subs`, `_eval_evalf` and `_eval_simplify`,
//! which the kernel reaches through the family hooks (`crate::ext`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::ControlClass;
use crate::{EvalfOptions, Expr, Node, Result, prec_to_dps};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlKernelHooksContextInternal {
    /// `TransferFunction._eval_subs` (`PIDController` inherits it).
    fn control_eval_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Option<Expr>>;
    /// `_eval_evalf` of `StateSpace`, `TransferFunctionMatrix`,
    /// `TransferFunction` and `PIDController`.
    fn control_eval_evalf(&self, x: &Expr, prec: i64) -> Option<Expr>;
    /// `_eval_simplify` of `TransferFunctionMatrix`, `TransferFunction` and
    /// `PIDController`.
    fn control_eval_simplify(&self, e: &Expr) -> Result<Expr>;
}

impl ControlKernelHooksContextInternal for crate::Context {
    fn control_eval_subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Result<Option<Expr>> {
        let Node::Compound(_, a) = e.node() else {
            return Ok(None);
        };
        let num = self.subs(&a[0], old, new)?;
        let den = self.subs(&a[1], old, new)?;
        let changed =
            self.control_new(ControlClass::TransferFunction, vec![num, den, a[2].clone()])?;
        Ok(Some(if old == &a[2] { e.clone() } else { changed }))
    }
    fn control_eval_evalf(&self, x: &Expr, prec: i64) -> Option<Expr> {
        let Node::Compound(_, a) = x.node() else {
            return None;
        };
        match ControlClass::of_expr(x)? {
            ControlClass::StateSpace => {
                let mut mats = Vec::new();
                for mat in x.args() {
                    let mut m = bela_core::matrix_node::to_matrix(mat).ok()?;
                    for v in &mut m.data {
                        *v = self
                            .evalf(v, prec_to_dps(prec), &EvalfOptions::default())
                            .ok()?;
                    }
                    mats.push(bela_core::matrix_node::from_matrix(self, &m));
                }
                self.control_new(ControlClass::StateSpace, mats).ok()
            }
            ControlClass::TransferFunctionMatrix => {
                let matrix = self.control_matrix_of(x).ok()?;
                let mut matrix = bela_core::matrix_node::to_matrix(&matrix).ok()?;
                for value in &mut matrix.data {
                    *value = self
                        .evalf(value, prec_to_dps(prec), &EvalfOptions::default())
                        .ok()?;
                }
                self.control_tfm_from_matrix(
                    &bela_core::matrix_node::from_matrix(self, &matrix),
                    self.control_var(x).ok()?,
                )
                .ok()
            }
            ControlClass::TransferFunction | ControlClass::PIDController => {
                let num = self.eval_evalf(&a[0], prec)?;
                let den = self.eval_evalf(&a[1], prec)?;
                self.control_new(ControlClass::TransferFunction, vec![num, den, a[2].clone()])
                    .ok()
            }
            _ => None,
        }
    }
    fn control_eval_simplify(&self, e: &Expr) -> Result<Expr> {
        match (ControlClass::of_expr(e), e.node()) {
            (Some(ControlClass::TransferFunctionMatrix), _) => self.control_tfm_simplify(e),
            (_, Node::Compound(_, a)) => self.control_tf_simplify(a),
            _ => Ok(e.clone()),
        }
    }
}
