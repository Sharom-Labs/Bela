//! `harmonic._eval_expand_func`: integer shifts of the argument, and the
//! closed form at rational arguments (Gauss's digamma theorem).
#[allow(unused_imports)]
use crate::prelude::*;

use super::integer;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::order::sympy_args;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumbersHarmonicContext {
    /// `harmonic(n, m)._eval_rewrite_as_zeta(n, m)`:
    /// `Piecewise((polygamma(0, n + 1) + EulerGamma, Eq(m, 1)),
    /// (zeta(m) - zeta(m, n + 1), True))`.
    fn harmonic_as_zeta(&self, n: &Expr, m: &Expr) -> crate::Result<Expr>;
}

impl NumbersHarmonicContext for crate::Context {
    fn harmonic_as_zeta(&self, n: &Expr, m: &Expr) -> crate::Result<Expr> {
        let one = self.one();
        let n1 = self.add([n.clone(), one.clone()])?;
        let z = self.func(Func::Zeta, std::slice::from_ref(m))?;
        let z1 = self.func(Func::Zeta, &[m.clone(), n1.clone()])?;
        let other = self.add([z, self.mul([self.int(-1), z1])?])?;
        let pg0 = self.func(Func::Polygamma, &[self.zero(), n1])?;
        let first = self.add([pg0, self.special(Special::EulerGamma)])?;
        let eq = self.relational(crate::expr::Compound::Equality, m, &one)?;
        let pairs = [
            self.expr_cond_pair_new(&first, &eq)?,
            self.expr_cond_pair_new(&other, &self.special(Special::True))?,
        ];
        self.func(Func::Piecewise, &pairs)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumbersHarmonicContextInternal {
    /// `harmonic(n, m)._eval_expand_func()`, or None for `self`.
    fn harmonic_expand_func(&self, args: &[Expr]) -> Option<Expr>;
    /// `harmonic(n, m)._eval_rewrite_as_polygamma(n, m)` for an order that
    /// is a positive integer (`m` is `None` for the default, 1):
    /// `polygamma(0, n + 1) + EulerGamma` for `m = 1`, else
    /// `(-1)**m*(polygamma(m - 1, 1) - polygamma(m - 1, n + 1))/gamma(m)`.
    fn harmonic_as_polygamma(&self, n: &Expr, m: Option<&Expr>) -> Option<Expr>;
}

impl NumbersHarmonicContextInternal for crate::Context {
    fn harmonic_expand_func(&self, args: &[Expr]) -> Option<Expr> {
        let n = &args[0];
        if args
            .get(1)
            .is_some_and(|m| !(m.is_one() && integer(m).is_some()))
        {
            return None;
        }
        if let Node::Add(_) = n.node() {
            let off = sympy_args(n)[0].clone();
            let nnew = self.sub_(n, &off);
            if let Some(o) = integer(&off).and_then(Integer::to_i64) {
                let h = self.func_(Func::Harmonic, vec![nnew.clone()]);
                let recip =
                    |i: i64| self.div_(&self.one(), &self.add_(vec![nnew.clone(), self.int(i)]));
                let mut terms: Vec<Expr> = if o > 0 {
                    (1..=o).rev().map(recip).collect()
                } else {
                    (o + 1..=0).rev().map(|i| self.neg_(&recip(i))).collect()
                };
                if o != 0 {
                    terms.push(h);
                    return Some(self.add_(terms));
                }
            }
        }
        let (p, q) = match n.as_number()? {
            Number::Integer(i) => (i.clone(), Integer::ONE),
            Number::Rational(r) => (r.numer().clone(), r.denom().clone()),
            _ => return None,
        };
        let (p, q) = (p.to_i64()?, q.to_i64()?);
        let u = p.div_euclid(q);
        let p = p - u * q;
        if !(u >= 0 && p > 0 && q > 0 && p < q) {
            return None;
        }
        let r = || -> crate::Result<Expr> {
            let k = self.dummy(Some("k"), &[], None)?;
            let pi = self.special(Special::Pi);
            let (pe, qe) = (self.int(p), self.int(q));
            // q * Sum(1 / (q * k + p), (k, 0, u))
            let qk = self.add_(vec![self.mul_(vec![qe.clone(), k.clone()]), pe.clone()]);
            let s1 = self.sum1(&self.div_(&self.one(), &qk), &k, &self.zero(), &self.int(u))?;
            let t1 = self.mul_(vec![qe.clone(), s1]);
            // 2 * Sum(cos((2*pi*p*k)/q) * log(sin((pi*k)/q)), (k, 1, floor((q - 1)/2)))
            let c = self.func_(
                Func::Cos,
                vec![self.div_(
                    &self.mul_(vec![self.int(2), pi.clone(), pe.clone(), k.clone()]),
                    &qe,
                )],
            );
            let s = self.func_(
                Func::Sin,
                vec![self.div_(&self.mul_(vec![pi.clone(), k.clone()]), &qe)],
            );
            let l = self.func_(Func::Log, vec![s]);
            let hi = self.func_(
                Func::Floor,
                vec![self.div_(&self.sub_(&qe, &self.one()), &self.int(2))],
            );
            let s2 = self.sum1(&self.mul_(vec![c, l]), &k, &self.one(), &hi)?;
            let t2 = self.mul_(vec![self.int(2), s2]);
            // (pi / 2) * cot((pi * p) / q) + log(2 * q)
            let cot = self.func_(
                Func::Cot,
                vec![self.div_(&self.mul_(vec![pi.clone(), pe.clone()]), &qe)],
            );
            let t3 = self.add_(vec![
                self.mul_(vec![self.div_(&pi, &self.int(2)), cot]),
                self.func_(Func::Log, vec![self.mul_(vec![self.int(2), qe])]),
            ]);
            Ok(self.sub_(&self.add_(vec![t1, t2]), &t3))
        };
        r().ok()
    }
    fn harmonic_as_polygamma(&self, n: &Expr, m: Option<&Expr>) -> Option<Expr> {
        use crate::assume::{Fact, ask};
        let one = self.one();
        let m = m.unwrap_or(&one);
        if ask(m, Fact::Integer) != Some(true) || ask(m, Fact::Positive) != Some(true) {
            return None;
        }
        let n1 = self.add_(vec![n.clone(), one.clone()]);
        if m.is_one() {
            let pg = self.func_(Func::Polygamma, vec![self.zero(), n1]);
            return Some(self.add_(vec![pg, self.special(Special::EulerGamma)]));
        }
        // For a symbolic order, Piecewise((..., Eq(m, 1)), (..., True))
        // stays a Piecewise.
        integer(m)?;
        let m1 = self.sub_(m, &one);
        let diff = self.sub_(
            &self.func_(Func::Polygamma, vec![m1.clone(), self.one()]),
            &self.func_(Func::Polygamma, vec![m1, n1]),
        );
        let sign = self.pow_(&self.int(-1), m);
        let g = self.func_(Func::Gamma, vec![m.clone()]);
        Some(self.div_(&self.mul_(vec![sign, diff]), &g))
    }
}
