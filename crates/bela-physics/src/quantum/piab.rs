//! The 1D particle in a box (`piab.py`): `PIABHamiltonian`, `PIABKet`
//! and `PIABBra`, of the box length `L` and mass `m`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{Opts, QArg, QRole, opt};
use super::spin::hbar;
use crate::{Expr, Func, Result, Special};

/// Whether a class is one of the particle-in-a-box classes (on `L2` over
/// the real line).
pub(crate) fn is_piab(r: QRole) -> bool {
    matches!(r, QRole::PIABHamiltonian | QRole::PIABKet | QRole::PIABBra)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumPiabContextInternal {
    /// `PIABKet._represent_XOp(basis, **options)`:
    /// `sqrt(2/L)*sin(n*pi*x/L)`, with the `subs` option substituted.
    fn piab_represent(&self, opts: &Opts) -> Result<Expr>;
    /// The built-in methods of the particle-in-a-box classes.
    fn piab_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
}

impl QuantumPiabContextInternal for crate::Context {
    fn piab_represent(&self, opts: &Opts) -> Result<Expr> {
        let (x, n, l) = (self.symbol("x"), self.symbol("n"), self.symbol("L"));
        let arg = self.div_(&self.mul_(vec![n, self.special(Special::Pi), x]), &l);
        let mut s = self.func(Func::Sin, &[arg])?;
        if let Some(QArg::List(pairs)) = opt(opts, "subs") {
            for p in pairs {
                if let QArg::List(kv) = p
                    && let [QArg::Expr(k), v] = kv.as_slice()
                    && let Some(v) = v.sympified()
                {
                    s = self.subs(&s, k, &v)?;
                }
            }
        }
        let c = self.sqrt(&self.div_(&self.integer(2), &l))?;
        Ok(self.mul_(vec![c, s]))
    }
    fn piab_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let other = || args.first().and_then(QArg::expr).cloned();
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        match (role, name) {
            // `(n**2*pi**2*hbar**2)/(2*m*L**2)*ket`
            (QRole::PIABHamiltonian, "_apply_operator_PIABKet") => {
                let ket = other()?;
                ex((|| {
                    let n = self.q_label(&ket)?[0].clone();
                    let two = self.integer(2);
                    let num = self.mul_(vec![
                        self.pow_(&n, &two),
                        self.pow_(&self.special(Special::Pi), &two),
                        self.pow_(&hbar(self)?, &two),
                    ]);
                    let den = self.mul_(vec![
                        two.clone(),
                        self.symbol("m"),
                        self.pow_(&self.symbol("L"), &two),
                    ]);
                    Ok(self.mul_(vec![self.div_(&num, &den), ket]))
                })())
            }
            (QRole::PIABKet, "_represent_default_basis" | "_represent_XOp") => {
                ex(self.piab_represent(opts))
            }
            (QRole::PIABKet, "_eval_innerproduct_PIABBra") => {
                let bra = other()?;
                ex((|| {
                    let b = self.q_label(&bra)?[0].clone();
                    let k = self.q_label(e)?[0].clone();
                    self.func(Func::KroneckerDelta, &[b, k])
                })())
            }
            _ => None,
        }
    }
}
