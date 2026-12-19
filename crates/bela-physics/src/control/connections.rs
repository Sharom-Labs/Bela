//! `Series`, `Parallel` and `Feedback` of SISO systems without state
//! space: `doit`, `-sys`, `Feedback.den` and `Feedback.sensitivity`, in
//! the order of SymPy's `lti.py`.
use super::ControlClass as C;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};

fn kind(e: &Expr) -> Option<C> {
    C::of_expr(e)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlConnectionsContext {
    /// `sys.doit()` of a `Series` or `Parallel`, or `sys.doit(cancel,
    /// expand)` of a `Feedback`, by the transfer-function formulas (no
    /// state-space path); anything else unchanged.
    fn control_siso_doit(&self, e: &Expr, cancel: bool, expand: bool) -> Result<Expr>;
    /// `-sys` of a `TransferFunction`, `Series`, `Parallel` or `Feedback`.
    fn control_neg(&self, e: &Expr) -> Result<Expr>;
    /// `Feedback.den`: `Parallel(TransferFunction(1, 1, var), loop)`, the
    /// loop `Series(sys2, *sys1)` negated for positive feedback.
    fn control_feedback_den(&self, e: &Expr) -> Result<Expr>;
    /// `Feedback.sensitivity`: `1/(1 - sign*sys1.to_expr()*sys2.to_expr())`.
    fn control_feedback_sensitivity(&self, e: &Expr) -> Result<Expr>;
}

impl ControlConnectionsContext for crate::Context {
    fn control_siso_doit(&self, e: &Expr, cancel: bool, expand: bool) -> Result<Expr> {
        let (Some(k), a) = (kind(e), e.args()) else {
            return Ok(e.clone());
        };
        match k {
            C::Series | C::Parallel => self.control_series_parallel_doit(e),
            C::Feedback => {
                let var = self.control_var(&a[0])?.clone();
                let unit = self.control_unit(&var, 1)?;
                let series = self.control_loop(a)?;
                let term = if a[2] == self.integer(-1) {
                    series
                } else {
                    self.control_neg(&series)?
                };
                let fn_ = self.doit(&a[0])?;
                let fd = self.control_series_parallel_doit(
                    &self.control_new(C::Parallel, vec![unit, term])?,
                )?;
                let (fnum, fden, fvar) = self.control_tf_parts(&fn_)?;
                let (dnum, dden, _) = self.control_tf_parts(&fd)?;
                let mut value = self.control_tf(
                    self.py_mul(fnum, dden)?,
                    self.py_mul(fden, dnum)?,
                    fvar.clone(),
                )?;
                if cancel {
                    value = self.control_tf_cancel(&value)?;
                }
                if expand {
                    value = self.control_tf_expand(&value)?;
                }
                Ok(value)
            }
            _ => Ok(e.clone()),
        }
    }
    fn control_neg(&self, e: &Expr) -> Result<Expr> {
        match kind(e) {
            Some(C::TransferFunction | C::PIDController) => self.control_tf_neg(e),
            Some(C::Series | C::Parallel) => {
                let unit = self.control_unit(self.control_var(e)?, -1)?;
                self.control_new(C::Series, vec![unit, e.clone()])
            }
            Some(C::Feedback) => {
                let a = e.args();
                let (s1, s2) = (self.control_neg(&a[0])?, self.control_neg(&a[1])?);
                self.control_new(C::Feedback, vec![s1, s2, a[2].clone()])
            }
            _ => Err(Error::Type(format!(
                "bad operand type for unary -: '{}'",
                crate::order::class_name(e)
            ))),
        }
    }
    fn control_feedback_den(&self, e: &Expr) -> Result<Expr> {
        let a = e.args();
        let unit = self.control_unit(self.control_var(e)?, 1)?;
        let series = self.control_loop(a)?;
        let term = if a[2] == self.one() {
            self.control_neg(&series)?
        } else {
            series
        };
        self.control_new(C::Parallel, vec![unit, term])
    }
    fn control_feedback_sensitivity(&self, e: &Expr) -> Result<Expr> {
        let a = e.args();
        let product = self.py_mul(&a[2], &self.control_to_expr(&a[0])?)?;
        let product = self.py_mul(&product, &self.control_to_expr(&a[1])?)?;
        let den = self.py_sub(&self.one(), &product)?;
        self.py_div(&self.one(), &den)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlConnectionsContextInternal {
    /// `TransferFunction(1, 1, var)` and `TransferFunction(-1, 1, var)`.
    fn control_unit(&self, var: &Expr, sign: i64) -> Result<Expr>;
    /// `Series(sys2, *sys1)` of a `Feedback`'s arguments (`sys1`'s own
    /// arguments when it is a `Series`).
    fn control_loop(&self, a: &[Expr]) -> Result<Expr>;
}

impl ControlConnectionsContextInternal for crate::Context {
    fn control_unit(&self, var: &Expr, sign: i64) -> Result<Expr> {
        self.control_tf(self.integer(sign), self.one(), var.clone())
    }
    fn control_loop(&self, a: &[Expr]) -> Result<Expr> {
        let mut list = vec![a[1].clone()];
        if kind(&a[0]) == Some(C::Series) {
            list.extend_from_slice(a[0].args());
        } else {
            list.push(a[0].clone());
        }
        self.control_new(C::Series, list)
    }
}

/// Whether evaluating this immutable control tree visits a feedback node.
/// Used by adapters only to reproduce constructor class-metadata effects.
pub fn has_feedback(node: &crate::Expr) -> bool {
    matches!(node.node(), crate::Node::Compound(super::head::FEEDBACK, _))
        || node.args().iter().any(has_feedback)
}
