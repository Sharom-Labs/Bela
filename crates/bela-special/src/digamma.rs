//! `digamma` and `trigamma` (`sympy/functions/special/gamma_functions.py`):
//! `polygamma(0, z)` and `polygamma(1, z)`, which they evaluate to; their
//! methods (for the unevaluated classes) defer to `polygamma`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::expr::{Expr, Func, Special};
use bela_core::rewrite::Target;

/// The order of the `polygamma` of `digamma` (0) or `trigamma` (1).
fn order(f: Func) -> i64 {
    if f == Func::Digamma { 0 } else { 1 }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DigammaContextInternal {
    /// `polygamma(k, z)` of `digamma(z)` or `trigamma(z)`.
    fn digamma_as_polygamma(&self, f: Func, z: &Expr) -> Expr;
    /// `fdiff()`: `polygamma(k, z).fdiff()`, `polygamma(k + 1, z)`.
    fn digamma_fdiff(&self, f: Func, z: &Expr, i: usize) -> Option<Expr>;
    /// `_eval_is_real`, `_eval_is_positive` and `_eval_is_negative`: those
    /// of `polygamma(k, z)`.
    fn digamma_fact(&self, f: Func, z: &Expr, fact: Fact) -> Option<bool>;
    /// The rewrites of `digamma` and `trigamma` as `polygamma`,
    /// `harmonic` and (`trigamma`) `zeta`.
    fn digamma_rewrite(&self, f: Func, z: &Expr, t: Target) -> Option<Expr>;
}

impl DigammaContextInternal for crate::Context {
    fn digamma_as_polygamma(&self, f: Func, z: &Expr) -> Expr {
        self.sf2(Func::Polygamma, &self.int(order(f)), z)
    }
    fn digamma_fdiff(&self, f: Func, z: &Expr, i: usize) -> Option<Expr> {
        (i == 0).then(|| self.sf2(Func::Polygamma, &self.int(order(f) + 1), z))
    }
    fn digamma_fact(&self, f: Func, z: &Expr, fact: Fact) -> Option<bool> {
        match fact {
            Fact::Real | Fact::Positive | Fact::Negative => {
                ask(&self.digamma_as_polygamma(f, z), fact)
            }
            _ => None,
        }
    }
    fn digamma_rewrite(&self, f: Func, z: &Expr, t: Target) -> Option<Expr> {
        let one = self.one();
        let z1 = self.sub_(z, &one);
        Some(match (f, t) {
            (_, Target::Fn(Func::Polygamma)) => self.digamma_as_polygamma(f, z),
            // harmonic(z - 1) - S.EulerGamma
            (Func::Digamma, Target::Fn(Func::Harmonic)) => self.sub_(
                &self.sf1(Func::Harmonic, &z1),
                &self.special(Special::EulerGamma),
            ),
            // -harmonic(z - 1, 2) + pi**2 / 6
            (Func::Trigamma, Target::Fn(Func::Harmonic)) => {
                let h = self.sf2(Func::Harmonic, &z1, &self.int(2));
                let p = self.div_(&self.sqr(&self.pi_()), &self.int(6));
                self.a2(&self.neg_(&h), &p)
            }
            // zeta(2, z)
            (Func::Trigamma, Target::Zeta) => self.sf2(Func::Zeta, &self.int(2), z),
            _ => return None,
        })
    }
}
