//! Native MIMO connection validation and Basic.doit evaluation.
use super::ControlClass as C;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Node, Result};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlMimoContextInternal {
    fn control_signal_counts(&self, e: &Expr) -> Result<(usize, usize)>;
    fn control_mimo_new(&self, kind: C, args: Vec<Expr>) -> Result<Expr>;
    fn control_mimo_doit(&self, e: &Expr) -> Result<Expr>;
}

impl ControlMimoContextInternal for crate::Context {
    fn control_signal_counts(&self, e: &Expr) -> Result<(usize, usize)> {
        match e.node() {
            Node::Compound(crate::control::head::STATE_SPACE, _) => {
                let d = bela_core::matrix_node::to_matrix(&e.args()[3])?;
                Ok((d.cols, d.rows))
            }
            Node::Compound(
                crate::control::head::TRANSFER_FUNCTION
                | crate::control::head::PID_CONTROLLER
                | crate::control::head::SERIES
                | crate::control::head::PARALLEL
                | crate::control::head::FEEDBACK
                | crate::control::head::SISO,
                _,
            ) => Ok((1, 1)),
            Node::Compound(crate::control::head::TRANSFER_FUNCTION_MATRIX, _) => {
                let rows = e.args()[0].args();
                Ok((rows[0].args().len(), rows.len()))
            }
            Node::Compound(crate::control::head::MIMO_SERIES, a) => Ok((
                self.control_signal_counts(&a[0])?.0,
                self.control_signal_counts(a.last().unwrap())?.1,
            )),
            Node::Compound(
                crate::control::head::MIMO_PARALLEL | crate::control::head::MIMO_FEEDBACK,
                a,
            ) => self.control_signal_counts(&a[0]),
            _ => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'num_inputs'",
                crate::order::class_name(e)
            ))),
        }
    }
    fn control_mimo_new(&self, kind: C, args: Vec<Expr>) -> Result<Expr> {
        let mut args = if kind == C::MIMOParallel {
            let mut out = Vec::new();
            for v in args {
                if matches!(
                    v.node(),
                    Node::Compound(crate::control::head::MIMO_PARALLEL, _)
                ) {
                    out.extend_from_slice(v.args());
                } else {
                    out.push(v);
                }
            }
            out
        } else {
            args
        };
        if args.is_empty() {
            return Err(Error::InvalidArgument(
                "At least 1 argument must be passed.".into(),
            ));
        }
        let mut vars = crate::hash::ExprSet::default();
        for v in &args {
            if !matches!(
                v.node(),
                Node::Compound(
                    crate::control::head::MIMO
                        | crate::control::head::TRANSFER_FUNCTION_MATRIX
                        | crate::control::head::MIMO_SERIES
                        | crate::control::head::MIMO_PARALLEL
                        | crate::control::head::MIMO_FEEDBACK,
                    _
                )
            ) {
                return Err(Error::Type("All arguments must be of type <class 'sympy.physics.control.lti.MIMOLinearTimeInvariant'>.".into()));
            }
            vars.insert(self.control_var(v)?.clone());
        }
        if vars.len() != 1 {
            return Err(Error::InvalidArgument(format!(
                "All transfer functions should use the same complex variable of the\nLaplace transform. {} different values found.",
                vars.len()
            )));
        }
        if kind == C::MIMOSeries {
            for i in 0..args.len() - 1 {
                if self.control_signal_counts(&args[i])?.1
                    != self.control_signal_counts(&args[i + 1])?.0
                {
                    return Err(Error::InvalidArgument("Number of input signals do not match the number of output signals of adjacent systems for some args.".into()));
                }
            }
        } else {
            for v in &args {
                if matches!(
                    v.node(),
                    Node::Compound(crate::control::head::MIMO_FEEDBACK, _)
                ) {
                    return Err(Error::Attribute(
                        "'MIMOFeedback' object has no attribute 'shape'".into(),
                    ));
                }
            }
            let shape = self.control_signal_counts(&args[0])?;
            for v in &args {
                if self.control_signal_counts(v)? != shape {
                    return Err(Error::Type("Shape of all the args is not equal.".into()));
                }
            }
        }
        Ok(self.intern_physics(Node::Compound(
            kind.head(),
            std::mem::take(&mut args).into(),
        )))
    }
    fn control_mimo_doit(&self, e: &Expr) -> Result<Expr> {
        let (Some(kind), Node::Compound(_, a)) = (C::of_expr(e), e.node()) else {
            return Ok(e.clone());
        };
        let var = self.control_var(e)?.clone();
        let mut matrices = Vec::new();
        let mut mapping = Vec::new();
        let items: Vec<_> = if kind == C::MIMOSeries {
            a.iter().rev().collect()
        } else {
            a.iter().collect()
        };
        for v in items {
            let mat = self.control_matrix_of(&self.doit(v)?)?;
            if kind == C::MIMOSeries {
                let d = self.dummy(None, &[], None)?;
                matrices.push(self.subs(&mat, &var, &d)?);
                mapping.push((d, var.clone()));
            } else {
                matrices.push(mat);
            }
        }
        let res = if kind == C::MIMOSeries {
            bela_matrices::expressions::matmul::new_evaluated(self, matrices)?
        } else {
            bela_matrices::expressions::matadd::new_evaluated(self, matrices)?
        };
        let tfm = self.control_tfm_from_matrix(&res, &var)?;
        let mut tfm = tfm;
        for (d, var) in mapping {
            tfm = self.subs(&tfm, &d, &var)?;
        }
        Ok(tfm)
    }
}

/// Signal counts from a canonical engine control node. Runtime protocols read
/// their live public properties instead of using this nominal representation.
pub fn signal_counts(ctx: &Context, node: &Expr) -> Result<(usize, usize)> {
    ctx.control_signal_counts(node)
}
