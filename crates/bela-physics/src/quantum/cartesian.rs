//! Cartesian operators and states (`cartesian.py`): `XOp`, `YOp`, `ZOp`,
//! `PxOp`, the position and momentum eigenstates `XKet`, `XBra`, `PxKet`,
//! `PxBra` and the 3D position eigenstates `PositionKet3D`,
//! `PositionBra3D`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{Opts, QArg, QRole, opt};
use super::spin::hbar;
use crate::error::Error;
use crate::{Expr, Func, Result, Special};

/// The default label of a cartesian class (`default_args()`).
pub(crate) fn default_labels(r: QRole) -> Option<&'static [&'static str]> {
    Some(match r {
        QRole::XOp => &["X"],
        QRole::YOp => &["Y"],
        QRole::ZOp => &["Z"],
        QRole::PxOp => &["Px"],
        QRole::XKet | QRole::XBra => &["x"],
        QRole::PxKet | QRole::PxBra => &["px"],
        QRole::PositionState3D => &["x", "y", "z"],
        _ => return None,
    })
}

/// The dual class of a cartesian state class.
pub(crate) fn cartesian_dual(r: QRole) -> Option<QRole> {
    Some(match r {
        QRole::XKet => QRole::XBra,
        QRole::XBra => QRole::XKet,
        QRole::PxKet => QRole::PxBra,
        QRole::PxBra => QRole::PxKet,
        QRole::PositionKet3D => QRole::PositionBra3D,
        QRole::PositionBra3D => QRole::PositionKet3D,
        _ => return None,
    })
}

/// Whether a class is one of the cartesian operators (with an `L2` space
/// over the real line).
pub(crate) fn is_cartesian_op(r: QRole) -> bool {
    matches!(r, QRole::XOp | QRole::YOp | QRole::ZOp | QRole::PxOp)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumCartesianContextInternal {
    /// `L2(Interval(-oo, oo))`.
    fn real_line_space(&self) -> Result<Expr>;
    fn delta(&self, x: Expr) -> Result<Expr>;
    /// `exp(sign*I*a*b/hbar)/sqrt(2*pi*hbar)`.
    fn plane_wave(&self, sign: i64, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `XOp._represent_PxKet` (`sign` 1) or `PxOp._represent_XKet` (`-1`).
    fn cartesian_represent(&self, basis: &Expr, sign: i64, opts: &Opts) -> Result<Expr>;
    /// The built-in methods of the cartesian classes.
    fn cartesian_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
}

impl QuantumCartesianContextInternal for crate::Context {
    fn real_line_space(&self) -> Result<Expr> {
        let line = self.interval(
            &self.special(Special::NegativeInfinity),
            &self.special(Special::Infinity),
            false,
            false,
        )?;
        self.q_role_new(QRole::L2, vec![line])
    }
    fn delta(&self, x: Expr) -> Result<Expr> {
        self.func(Func::DiracDelta, &[x])
    }
    fn plane_wave(&self, sign: i64, a: &Expr, b: &Expr) -> Result<Expr> {
        let h = hbar(self)?;
        let i = self.imaginary_unit();
        let arg = self.mul_(vec![
            self.integer(sign),
            i,
            a.clone(),
            b.clone(),
            self.pow_(&h, &self.integer(-1)),
        ]);
        let e = self.func(Func::Exp, &[arg])?;
        let norm = self.sqrt(&self.mul_(vec![self.integer(2), self.special(Special::Pi), h]))?;
        Ok(self.div_(&e, &norm))
    }
    fn cartesian_represent(&self, basis: &Expr, sign: i64, opts: &Opts) -> Result<Expr> {
        let index = match opt(opts, "index") {
            Some(QArg::Int(i)) => *i,
            Some(QArg::Expr(x)) => x
                .as_number()
                .and_then(|n| n.as_integer()?.to_i64())
                .unwrap_or(1),
            _ => 1,
        };
        let o: Opts = vec![("start_index".into(), QArg::Int(index))];
        let states = match self.q_method(basis, "_enumerate_state", &[QArg::Int(2)], &o) {
            Some(r) => match r? {
                QArg::List(v) => v.into_iter().filter_map(|x| x.expr().cloned()).collect(),
                _ => vec![],
            },
            None => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute '_enumerate_state'",
                    super::qexpr::class_name(basis)
                )));
            }
        };
        let states: Vec<Expr> = states;
        if states.len() < 2 {
            return Err(Error::Index("list index out of range".into()));
        }
        let c1 = states[0].args()[0].clone();
        let c2 = states[1].args()[0].clone();
        let d = self.q_role_new(QRole::DifferentialOperator, vec![c1.clone()])?;
        let delta = self.delta(self.sub_(&c1, &c2))?;
        Ok(self.mul_(vec![
            self.integer(sign),
            self.imaginary_unit(),
            hbar(self)?,
            self.mul_(vec![d, delta]),
        ]))
    }
    fn cartesian_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let arg0 = || args.first().and_then(QArg::expr).cloned();
        let lab = |x: &Expr, k: usize| x.args().get(k).cloned();
        match (role, name) {
            (QRole::XOp, "_eval_commutator_PxOp") => {
                ex(hbar(self).map(|h| self.mul_(vec![self.imaginary_unit(), h])))
            }
            (QRole::XOp, "_apply_operator_XKet") | (QRole::PxOp, "_apply_operator_PxKet") => {
                let k = arg0()?;
                ex(Ok(self.mul_(vec![lab(&k, 0)?, k])))
            }
            (QRole::XOp | QRole::YOp | QRole::ZOp, "_apply_operator_PositionKet3D") => {
                let k = arg0()?;
                let n = match role {
                    QRole::XOp => 0,
                    QRole::YOp => 1,
                    _ => 2,
                };
                ex(Ok(self.mul_(vec![lab(&k, n)?, k])))
            }
            (QRole::XOp, "_represent_PxKet") => ex(self.cartesian_represent(&arg0()?, 1, opts)),
            (QRole::PxOp, "_represent_XKet") => ex(self.cartesian_represent(&arg0()?, -1, opts)),
            (QRole::XKet | QRole::PxKet, "_enumerate_state") => {
                let num = match args.first() {
                    Some(QArg::Int(n)) => *n,
                    Some(QArg::Expr(x)) => x.as_number().and_then(|n| n.as_integer()?.to_i64())?,
                    _ => 0,
                };
                Some(
                    self.enumerate_continuous_1d(e, num, opts)
                        .map(|v| QArg::List(v.into_iter().map(QArg::Expr).collect())),
                )
            }
            (QRole::XKet, "_eval_innerproduct_XBra")
            | (QRole::PxKet, "_eval_innerproduct_PxBra") => {
                let b = arg0()?;
                ex(self.delta(self.sub_(&lab(e, 0)?, &lab(&b, 0)?)))
            }
            (QRole::XKet, "_eval_innerproduct_PxBra") => {
                let b = arg0()?;
                ex(self.plane_wave(-1, &lab(e, 0)?, &lab(&b, 0)?))
            }
            (QRole::PxKet, "_eval_innerproduct_XBra") => {
                let b = arg0()?;
                ex(self.plane_wave(1, &lab(e, 0)?, &lab(&b, 0)?))
            }
            (QRole::PositionKet3D, "_eval_innerproduct_PositionBra3D") => {
                let b = arg0()?;
                ex((|| {
                    let d = (0..3)
                        .map(|k| {
                            let (x, y) = (lab(e, k), lab(&b, k));
                            match (x, y) {
                                (Some(x), Some(y)) => self.delta(self.sub_(&x, &y)),
                                _ => Err(Error::Index("tuple index out of range".into())),
                            }
                        })
                        .collect::<Result<Vec<_>>>()?;
                    Ok(self.mul_(d))
                })())
            }
            _ => None,
        }
    }
}
