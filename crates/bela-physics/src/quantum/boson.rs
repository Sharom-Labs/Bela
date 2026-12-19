//! Bosonic operators, Fock states and coherent states (`boson.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::fermion::is_annihilation;
use super::registry::{Opts, QArg, QRole, opt};
use crate::display::to_str;
use crate::opaque::OpaqueClass;
use crate::{Expr, Func, Result};

fn independent(opts: &Opts) -> bool {
    matches!(opt(opts, "independent"), Some(QArg::Bool(true)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumBosonContextInternal {
    /// `BosonOp(name, annihilation=True)` (the flag as `Integer`).
    fn boson_op_new(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;
    /// `BosonOp._eval_adjoint()`: `BosonOp(str(name), not annihilation)`.
    fn boson_adjoint(&self, e: &Expr) -> Result<Expr>;
    /// `exp(-(|a|**2 + |b|**2 - 2*conjugate(b)*a)/2)`.
    fn coherent_overlap(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// The built-in methods of the boson classes.
    fn boson_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
}

impl QuantumBosonContextInternal for crate::Context {
    fn boson_op_new(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        self.fermion_op_new(class, args)
    }
    fn boson_adjoint(&self, e: &Expr) -> Result<Expr> {
        let name = self.symbol(&to_str(&e.args()[0]));
        let flag = if is_annihilation(e) {
            self.zero()
        } else {
            self.one()
        };
        self.q_role_new(QRole::BosonOp, vec![name, flag])
    }
    fn coherent_overlap(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        let abs2 = |x: &Expr| -> Result<Expr> {
            Ok(self.pow_(
                &self.func(Func::Abs, std::slice::from_ref(x))?,
                &self.integer(2),
            ))
        };
        let cross = self.mul_(vec![self.integer(-2), self.conjugate_(b), a.clone()]);
        let s = self.add_(vec![abs2(a)?, abs2(b)?, cross]);
        let arg = self.div_(&self.mul_(vec![self.integer(-1), s]), &self.integer(2));
        self.func(Func::Exp, &[arg])
    }
    fn boson_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let other = || args.first().and_then(QArg::expr).cloned();
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let label = |x: &Expr| x.args().first().cloned();
        match (role, name) {
            (QRole::BosonOp, "_eval_commutator_BosonOp") => {
                let o = other()?;
                if e.args()[0] == o.args()[0] {
                    if !is_annihilation(e) && is_annihilation(&o) {
                        return ex(Ok(self.integer(-1)));
                    }
                } else if independent(opts) {
                    return ex(Ok(self.zero()));
                }
                Some(Ok(QArg::None))
            }
            (QRole::BosonOp, "_eval_commutator_FermionOp") => ex(Ok(self.zero())),
            (QRole::BosonOp, "_eval_anticommutator_BosonOp") => {
                if independent(opts) {
                    ex(Ok(self.mul_(vec![self.integer(2), e.clone(), other()?])))
                } else {
                    Some(Ok(QArg::None))
                }
            }
            (QRole::BosonFockKet, "_eval_innerproduct_BosonFockBra") => {
                let b = other()?;
                ex(self.func(Func::KroneckerDelta, &[label(e)?, label(&b)?]))
            }
            (QRole::BosonFockKet, "_apply_from_right_to_BosonOp") => {
                let op = other()?;
                let n = label(e)?;
                ex((|| {
                    let (k, m) = if is_annihilation(&op) {
                        (n.clone(), self.sub_(&n, &self.one()))
                    } else {
                        let up = self.add_(vec![n.clone(), self.one()]);
                        (up.clone(), up)
                    };
                    let ket = self.q_role_new(QRole::BosonFockKet, vec![m])?;
                    Ok(self.mul_(vec![self.sqrt(&k)?, ket]))
                })())
            }
            (QRole::BosonCoherentKet, "_eval_innerproduct_BosonCoherentBra") => {
                let b = other()?;
                let (a, bb) = (label(e)?, label(&b)?);
                if a == bb {
                    return ex(Ok(self.one()));
                }
                ex(self.coherent_overlap(&a, &bb))
            }
            (QRole::BosonCoherentKet, "_apply_from_right_to_BosonOp") => {
                if is_annihilation(&other()?) {
                    ex(Ok(self.mul_(vec![label(e)?, e.clone()])))
                } else {
                    Some(Ok(QArg::None))
                }
            }
            (QRole::BosonCoherentBra, "_apply_operator_BosonOp") => {
                if !is_annihilation(&other()?) {
                    ex(Ok(self.mul_(vec![label(e)?, e.clone()])))
                } else {
                    Some(Ok(QArg::None))
                }
            }
            _ => None,
        }
    }
}
