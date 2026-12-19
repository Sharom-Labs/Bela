//! Fermionic operators and Fock states (`fermion.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{Opts, QArg, QRole, opt};
use crate::assume::{Fact, ask};
use crate::display::to_str;
use crate::error::Error;
use crate::opaque::OpaqueClass;
use crate::{Expr, Func, Node, Result, Special};

/// `bool(op.args[1])`.
pub(crate) fn is_annihilation(op: &Expr) -> bool {
    !op.args()[1].is_zero()
}

fn independent(opts: &Opts) -> bool {
    matches!(opt(opts, "independent"), Some(QArg::Bool(true)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumFermionContextInternal {
    /// `FermionOp(name, annihilation=True)`.
    fn fermion_op_new(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;
    /// `FermionFockKet(n)` / `FermionFockBra(n)`.
    fn fermion_fock_new(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;
    /// `FermionOp._eval_adjoint()`.
    fn fermion_adjoint(&self, e: &Expr) -> Result<Expr>;
    /// `FermionOp._eval_power(exp)`: `None` for a plain power.
    fn fermion_power(&self, e: &Expr, exp: &Expr) -> Option<Result<Expr>>;
    /// The built-in methods of the fermion classes.
    fn fermion_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
}

impl QuantumFermionContextInternal for crate::Context {
    fn fermion_op_new(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        let flag = |e: &Expr| -> Result<Expr> {
            match e.node() {
                Node::Special(Special::True) => Ok(self.one()),
                Node::Special(Special::False) => Ok(self.zero()),
                _ => match e.as_number() {
                    Some(crate::number::Number::Integer(_)) => Ok(e.clone()),
                    _ => self.func(Func::Floor, std::slice::from_ref(e)),
                },
            }
        };
        let args = match args {
            [n] => vec![n.clone(), self.one()],
            [n, a] => vec![n.clone(), flag(a)?],
            _ => {
                return Err(Error::InvalidArgument(format!(
                    "1 or 2 parameters expected, got ({})",
                    args.iter().map(to_str).collect::<Vec<_>>().join(", ")
                )));
            }
        };
        self.q_raw(class, args)
    }
    fn fermion_fock_new(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        let ok = matches!(args, [n] if n.is_zero() || n.is_one());
        if !ok {
            return Err(Error::InvalidArgument("n must be 0 or 1".into()));
        }
        self.q_raw(class, args.to_vec())
    }
    fn fermion_adjoint(&self, e: &Expr) -> Result<Expr> {
        let a = e.args();
        let flag = if is_annihilation(e) {
            self.zero()
        } else {
            self.one()
        };
        self.q_role_new(QRole::FermionOp, vec![a[0].clone(), flag])
    }
    fn fermion_power(&self, e: &Expr, exp: &Expr) -> Option<Result<Expr>> {
        if exp.is_zero() {
            return Some(Ok(self.one()));
        }
        if exp.is_one() {
            return Some(Ok(e.clone()));
        }
        if (exp.as_number().is_some() || matches!(exp.node(), Node::Mul(_) | Node::Special(_)))
            && ask(exp, Fact::ExtendedReal) == Some(false)
        {
            return Some(Err(Error::Type(format!(
                "Invalid comparison of non-real {}",
                to_str(exp)
            ))));
        }
        let one = self.one();
        if self.is_gt(exp, &one) == Some(true) && ask(exp, Fact::Integer) == Some(true) {
            return Some(Ok(self.zero()));
        }
        if self.is_lt(exp, &self.zero()) == Some(true) || ask(exp, Fact::Integer) == Some(false) {
            return Some(Err(Error::InvalidArgument(
                "Fermionic operators can only be raised to a positive integer power".into(),
            )));
        }
        None
    }
    fn fermion_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let other = || args.first().and_then(QArg::expr).cloned();
        let ex = |x: Expr| Some(Ok(QArg::Expr(x)));
        match (role, name) {
            (QRole::FermionOp, "_eval_commutator_FermionOp") => {
                if independent(opts) {
                    ex(self.zero())
                } else {
                    Some(Ok(QArg::None))
                }
            }
            (QRole::FermionOp, "_eval_anticommutator_FermionOp") => {
                let o = other()?;
                if e.args()[0] == o.args()[0] {
                    if !is_annihilation(e) && is_annihilation(&o) {
                        return ex(self.one());
                    }
                } else if independent(opts) {
                    return ex(self.mul_(vec![self.integer(2), e.clone(), o]));
                }
                Some(Ok(QArg::None))
            }
            (QRole::FermionOp, "_eval_anticommutator_BosonOp") => {
                ex(self.mul_(vec![self.integer(2), e.clone(), other()?]))
            }
            (QRole::FermionOp, "_eval_commutator_BosonOp") => ex(self.zero()),
            (QRole::FermionFockKet, "_eval_innerproduct_FermionFockBra") => {
                let bra = other()?;
                let n = self.q_label(e).ok()?[0].clone();
                let m = self.q_label(&bra).ok()?[0].clone();
                Some(self.func(Func::KroneckerDelta, &[n, m]).map(QArg::Expr))
            }
            (QRole::FermionFockKet, "_apply_from_right_to_FermionOp") => {
                let op = other()?;
                let n = &e.args()[0];
                let r = if is_annihilation(&op) {
                    if n.is_one() {
                        self.q_role_new(QRole::FermionFockKet, vec![self.zero()])
                    } else {
                        Ok(self.zero())
                    }
                } else if n.is_zero() {
                    self.q_role_new(QRole::FermionFockKet, vec![self.one()])
                } else {
                    Ok(self.zero())
                };
                Some(r.map(QArg::Expr))
            }
            _ => None,
        }
    }
}
