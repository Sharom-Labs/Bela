//! Native interconnection evaluation used by Basic.doit/simplify.
use super::ControlClass as C;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Expr, Node, Result};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlEvaluateContext {
    /// `sys.to_expr()` of a `TransferFunction`, `Series`, `Parallel` or
    /// `Feedback` (anything else unchanged).
    fn control_to_expr(&self, e: &Expr) -> Result<Expr>;
    /// `sys.doit()` of an interconnection: the equivalent
    /// `TransferFunction` (anything else unchanged).
    fn control_doit(&self, e: &Expr) -> Result<Expr>;
}

impl ControlEvaluateContext for crate::Context {
    fn control_to_expr(&self, e: &Expr) -> Result<Expr> {
        let (Some(k), Node::Compound(_, a)) = (C::of_expr(e), e.node()) else {
            return Ok(e.clone());
        };
        match k {
            C::TransferFunction | C::PIDController => {
                let inv = self.pow_unevaluated(&a[1], &self.int(-1))?;
                if a[0] == self.one() {
                    Ok(inv)
                } else {
                    self.mul_unevaluated(vec![a[0].clone(), inv])
                }
            }
            C::Series | C::Parallel => {
                let terms = a
                    .iter()
                    .map(|v| self.control_to_expr(v))
                    .collect::<Result<Vec<_>>>()?;
                if k == C::Series {
                    self.mul_unevaluated(terms)
                } else {
                    self.add_unevaluated(terms)
                }
            }
            C::Feedback => self.control_to_expr(&self.control_doit(e)?),
            _ => Ok(e.clone()),
        }
    }
    fn control_doit(&self, e: &Expr) -> Result<Expr> {
        let (Some(k), Node::Compound(_, a)) = (C::of_expr(e), e.node()) else {
            return Ok(e.clone());
        };
        if super::state_connections::has_state(e)
            && matches!(
                k,
                C::Series
                    | C::Parallel
                    | C::MIMOSeries
                    | C::MIMOParallel
                    | C::Feedback
                    | C::MIMOFeedback
            )
        {
            return self.control_state_doit(e);
        }
        if k == C::MIMOFeedback {
            return self.control_mimo_feedback_doit(e);
        }
        if matches!(k, C::MIMOSeries | C::MIMOParallel) {
            return self.control_mimo_doit(e);
        }
        if k == C::PIDController {
            return self.control_new(C::TransferFunction, a[..3].to_vec());
        }
        self.control_series_parallel_doit(e)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlEvaluateContextInternal {
    /// `Series(...).doit()` and `Parallel(...).doit()` by the
    /// transfer-function formulas; a `Feedback` by
    /// [`Context::control_siso_doit`].
    fn control_series_parallel_doit(&self, e: &Expr) -> Result<Expr>;
}

impl ControlEvaluateContextInternal for crate::Context {
    fn control_series_parallel_doit(&self, e: &Expr) -> Result<Expr> {
        let (Some(k), Node::Compound(_, a)) = (C::of_expr(e), e.node()) else {
            return Ok(e.clone());
        };
        let var = match k {
            C::Series | C::Parallel | C::Feedback => self.control_var(e)?.clone(),
            _ => return Ok(e.clone()),
        };
        match k {
            C::Series => {
                let mut nums = Vec::new();
                let mut dens = Vec::new();
                for v in a.iter() {
                    let v = self.doit(v)?;
                    nums.push(v.args()[0].clone());
                }
                for v in a.iter() {
                    let v = self.doit(v)?;
                    dens.push(v.args()[1].clone());
                }
                self.control_new(
                    C::TransferFunction,
                    vec![self.mul_(nums), self.mul_(dens), var],
                )
            }
            C::Parallel => {
                let mut terms = Vec::new();
                for v in a.iter() {
                    terms.push(self.control_to_expr(&self.doit(v)?)?);
                }
                let (num, den) = self.as_numer_denom(&self.add_(terms));
                self.control_new(C::TransferFunction, vec![num, den, var])
            }
            C::Feedback => self.control_siso_doit(e, false, false),
            _ => Ok(e.clone()),
        }
    }
}
