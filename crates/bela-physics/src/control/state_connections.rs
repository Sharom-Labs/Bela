//! Pure-engine state connection evaluation; Python transports live views separately.
use super::ControlClass as C;
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Error, Expr, Node, Result};
use bela_matrix::prelude::DmContext as _;
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
fn is(e: &Expr, k: C) -> bool {
    C::of_expr(e) == Some(k)
}
/// Whether `e` is or holds a `StateSpace`.
pub fn has_state(e: &Expr) -> bool {
    is(e, C::StateSpace)
        || matches!(
            e.node(),
            Node::Compound(
                Compound::Ext(crate::ext::ExtHead {
                    family: crate::ext::families::CONTROL,
                    ..
                }),
                _
            )
        ) && e.args().iter().any(has_state)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlStateConnectionsContext {
    /// `sys.doit()` of a connection holding a `StateSpace`: the
    /// equivalent `StateSpace`.
    fn control_state_doit(&self, e: &Expr) -> Result<Expr>;
    /// `Feedback(...).doit()` or `MIMOFeedback(...).doit()` of systems
    /// holding a `StateSpace`.
    fn control_state_feedback(&self, args: &[Expr]) -> Result<Expr>;
}

impl ControlStateConnectionsContext for crate::Context {
    fn control_state_doit(&self, e: &Expr) -> Result<Expr> {
        let Some(k) = C::of_expr(e) else {
            return Ok(e.clone());
        };
        let args = e.args();
        if matches!(k, C::Feedback | C::MIMOFeedback) {
            return self.control_state_feedback(args);
        }
        let mut res = self.control_realize(&args[0])?;
        for a in &args[1..] {
            let a = self.control_realize(a)?;
            res = if matches!(k, C::Series | C::MIMOSeries) {
                self.control_ss_operator(&a, &res, true)?
            } else {
                self.control_ss_operator(&res, &a, false)?
            };
        }
        // Every state-space component contributes to the cascade. A singleton
        // is already realized above. SymPy 1.14 returns inside the Series loop
        // (dropping later components) and falls through for the singleton.
        Ok(res)
    }
    fn control_state_feedback(&self, args: &[Expr]) -> Result<Expr> {
        if matches!(args[2].node(),Node::Special(v) if v.is_boolean()) {
            return Err(Error::Type(
                "BooleanAtom not allowed in this context.".into(),
            ));
        }
        let first = self.control_realize(&args[0])?;
        let second = self.control_realize(&args[1])?;
        for v in [&first, &second] {
            if !super::state_ops::is_state(v) {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'A'",
                    crate::order::class_name(v)
                )));
            }
        }
        let [a1, b1, c1, d1] = self.control_ss_matrices(&first)?;
        let [a2, b2, c2, d2] = self.control_ss_matrices(&second)?;
        let sign = &args[2];
        let mul = |a: &Matrix, b: &Matrix| self.matrix_multiply(a, b, None);
        let add = |a: &Matrix, b: &Matrix| self.matrix_add(a, b);
        let scale = |a: &Matrix| self.matrix_scalar_mul(a, sign, true);
        let ii = Matrix::eye(self, d1.cols);
        let io = Matrix::eye(self, d1.rows);
        let e = self.matrix_inv(&self.matrix_sub(&ii, &mul(&scale(&d2), &d1)))?;
        let ed2 = mul(&e, &d2);
        let ec2 = mul(&e, &c2);
        let t1 = add(&io, &mul(&scale(&d1), &ed2));
        let t2 = add(&ii, &mul(&scale(&ed2), &d1));
        let a = add(&a1, &mul(&mul(&scale(&b1), &ed2), &c1))
            .row_join(&mul(&scale(&b1), &ec2))?
            .col_join(
                &mul(&mul(&b2, &t1), &c1)
                    .row_join(&add(&a2, &mul(&mul(&scale(&b2), &d1), &ec2)))?,
            )?;
        let b = mul(&b1, &t2).col_join(&mul(&mul(&b2, &d1), &t2))?;
        let c = mul(&t1, &c1).row_join(&mul(&scale(&d1), &ec2))?;
        let d = mul(&d1, &t2);
        self.control_state_pack(vec![a, b, c, d])
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlStateConnectionsContextInternal {
    fn control_state_connection_new(&self, kind: C, args: Vec<Expr>) -> Result<Expr>;
    fn control_state_pack(&self, mats: Vec<Matrix>) -> Result<Expr>;
    fn control_state_binary(&self, left: &Expr, right: &Expr, series: bool) -> Result<Expr>;
    /// `l * r` (`series`) or `l + r` of realized systems, as Python's
    /// operators dispatch them (a `TransferFunctionMatrix` operand is
    /// refused by `StateSpace`'s reflected operator).
    fn control_ss_operator(&self, l: &Expr, r: &Expr, series: bool) -> Result<Expr>;
}

impl ControlStateConnectionsContextInternal for crate::Context {
    fn control_state_connection_new(&self, kind: C, args: Vec<Expr>) -> Result<Expr> {
        if matches!(kind, C::Feedback | C::MIMOFeedback) {
            if args.len() != 3 {
                return Err(Error::Type("Feedback requires sys1, sys2, sign".into()));
            }
            for (i, name) in [(0, "sys1"), (1, "sys2")] {
                let allowed = if kind == C::Feedback {
                    matches!(
                        args[i].node(),
                        Node::Compound(
                            crate::control::head::TRANSFER_FUNCTION
                                | crate::control::head::PID_CONTROLLER
                                | crate::control::head::SERIES
                                | crate::control::head::STATE_SPACE
                                | crate::control::head::FEEDBACK,
                            _
                        )
                    )
                } else {
                    matches!(
                        args[i].node(),
                        Node::Compound(
                            crate::control::head::TRANSFER_FUNCTION_MATRIX
                                | crate::control::head::MIMO_SERIES
                                | crate::control::head::STATE_SPACE,
                            _
                        )
                    )
                };
                if !allowed {
                    return Err(Error::Type(format!(
                        "Unsupported type for `{name}` in Feedback."
                    )));
                }
            }
            let a = self.control_signal_counts(&args[0])?;
            let b = self.control_signal_counts(&args[1])?;
            if a.0 != b.1 || a.1 != b.0 {
                return Err(Error::InvalidArgument(
                    "Product of sys1 and sys2 must yield a square matrix.".into(),
                ));
            }
            if kind == C::Feedback && a != (1, 1) {
                return Err(Error::InvalidArgument(
                    "To use Feedback connection for MIMO systems use MIMOFeedback instead.".into(),
                ));
            }
            if args[2] != self.one() && args[2] != self.int(-1) {
                return Err(Error::InvalidArgument(
                    "Unsupported type for feedback.".into(),
                ));
            }
            return if kind == C::Feedback {
                self.control_feedback_from_validated_args(args)
            } else {
                self.control_mimo_feedback_from_validated_args(args)
            };
        }
        let mut flat = Vec::new();
        for a in args {
            if kind != C::MIMOSeries && is(&a, kind) {
                flat.extend_from_slice(a.args());
            } else {
                flat.push(a);
            }
        }
        let counts = flat
            .iter()
            .map(|v| self.control_signal_counts(v))
            .collect::<Result<Vec<_>>>()?;
        if matches!(kind, C::Series | C::MIMOSeries) {
            for i in 1..counts.len() {
                if counts[i].0 != counts[i - 1].1 {
                    return Err(Error::InvalidArgument("Systems with incompatible inputs and outputs cannot be connected in Series.".into()));
                }
            }
            if kind == C::Series && (counts[0].0 != 1 || counts.last().unwrap().1 != 1) {
                return Err(Error::InvalidArgument(
                    "To use Series connection for MIMO systems use MIMOSeries instead.".into(),
                ));
            }
        } else {
            for (i, count) in counts.iter().enumerate() {
                if kind == C::Parallel {
                    if *count != (1, 1) || is(&flat[i], C::TransferFunctionMatrix) {
                        return Err(Error::InvalidArgument(
                            "To use Parallel connection for MIMO systems use MIMOParallel instead."
                                .into(),
                        ));
                    }
                } else if count != &counts[0] {
                    return Err(Error::Shape("Systems with incompatible inputs and outputs cannot be connected in MIMOParallel.".into()));
                }
            }
        }
        self.control_state_connection_from_validated_args(kind, flat)
    }
    fn control_state_pack(&self, mats: Vec<Matrix>) -> Result<Expr> {
        self.control_new(
            C::StateSpace,
            mats.iter()
                .map(|m| bela_core::matrix_node::from_matrix(self, m))
                .collect(),
        )
    }
    fn control_state_binary(&self, left: &Expr, right: &Expr, series: bool) -> Result<Expr> {
        let [a, b, c, d] = self.control_ss_matrices(left)?;
        let [x, y, z, w] = self.control_ss_matrices(right)?;
        let (aa, bb, cc, dd) = if series {
            (
                x.row_join(&Matrix::zeros(self, x.rows, a.cols))?
                    .col_join(&self.matrix_multiply(&b, &z, None).row_join(&a)?)?,
                y.col_join(&self.matrix_multiply(&b, &w, None))?,
                self.matrix_multiply(&d, &z, None).row_join(&c)?,
                self.matrix_multiply(&d, &w, None),
            )
        } else {
            (
                a.row_join(&Matrix::zeros(self, a.rows, x.cols))?
                    .col_join(&Matrix::zeros(self, x.rows, a.cols).row_join(&x)?)?,
                b.col_join(&y)?,
                c.row_join(&z)?,
                self.matrix_add(&d, &w),
            )
        };
        self.control_state_pack(vec![aa, bb, cc, dd])
    }
    fn control_ss_operator(&self, l: &Expr, r: &Expr, series: bool) -> Result<Expr> {
        let l_state = super::state_ops::is_state(l);
        match (l_state, series) {
            (true, true) => self.control_ss_mul(l, r),
            (true, false) => self.control_ss_add(l, r),
            (false, true) => self.control_ss_mul(r, l).map_err(|_| {
                Error::InvalidArgument(
                    "Multiplication is only supported for 2 State Space models.".into(),
                )
            }),
            (false, false) => self.control_ss_add(r, l),
        }
    }
}
