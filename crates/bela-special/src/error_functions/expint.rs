//! The exponential and logarithmic integrals: `Ei`, `expint` (with `E1`),
//! `li` and `Li`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::util::*;
use crate::assume::facts;
use crate::expr::{Expr, Func};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ErrorFunctionsExpintContextInternal {
    /// `eval` of `Ei`, `expint`, `li` and `Li`.
    fn eval_expint_family(&self, f: Func, a: &[Expr]) -> Option<Expr>;
    /// `expint.eval(nu, z)`.
    fn eval_expint(&self, nu: &Expr, z: &Expr) -> Option<Expr>;
    /// `expint.fdiff`.
    fn expint_fdiff(&self, a: &[Expr], i: usize) -> Option<Expr>;
    /// `expint._eval_expand_func`: `self.rewrite(Ei).rewrite(expint)`.
    fn expint_expand_func(&self, e: &Expr, _a: &[Expr]) -> Option<Expr>;
}

impl ErrorFunctionsExpintContextInternal for crate::Context {
    fn eval_expint_family(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        let z = &a[0];
        match f {
            Func::Ei => {
                if facts(z).zero() == Some(true) {
                    return Some(self.neg_oo());
                } else if is_oo(z) {
                    return Some(self.oo());
                } else if is_neg_oo(z) {
                    return Some(self.zero());
                }
                let (nz, n) = self.extract_branch_factor(z, false);
                if n.is_zero() {
                    return None;
                }
                let branch = self.mul_(vec![self.int(2), self.i_unit(), self.pi_(), n]);
                Some(self.a2(&self.sf1(Func::Ei, &nz), &branch))
            }
            Func::Expint => self.eval_expint(&a[0], &a[1]),
            Func::LogIntegral => {
                if facts(z).zero() == Some(true) {
                    Some(self.zero())
                } else if is_int_one(z) {
                    Some(self.neg_oo())
                } else if is_oo(z) {
                    Some(self.oo())
                } else {
                    None
                }
            }
            Func::OffsetLogIntegral => {
                if is_oo(z) {
                    Some(self.oo())
                } else if is_int(z, 2) {
                    Some(self.zero())
                } else {
                    None
                }
            }
            _ => None,
        }
    }
    fn eval_expint(&self, nu: &Expr, z: &Expr) -> Option<Expr> {
        let nu2 = self.unpolarify_(nu);
        if *nu != nu2 {
            return Some(self.sf2(Func::Expint, &nu2, z));
        }
        let nu_int = as_int(nu);
        let two_nu = self.m2(&self.int(2), nu);
        if nu_int.is_some_and(|n| n <= 0) || (!is_integer_lit(nu) && is_integer_lit(&two_nu)) {
            let one_m = self.sub_(&self.one(), nu);
            let r = self.m2(
                &self.pow_(z, &self.sub_(nu, &self.one())),
                &self.sf2(Func::Uppergamma, &one_m, z),
            );
            return Some(self.unpolarify_(&self.expand_mul_deep(&r)));
        }
        // Extract branching information. This can be deduced from what is
        // explained in lowergamma.eval().
        let (z, n) = self.extract_branch_factor(z, false);
        if n.is_zero() {
            return None;
        }
        let pi = self.pi_();
        let i = self.i_unit();
        if facts(nu).integer() == Some(true) {
            if facts(nu).positive() != Some(true) {
                return None;
            }
            let nm1 = self.sub_(nu, &self.one());
            let t = self.mul_(vec![
                self.int(2),
                pi,
                i,
                n,
                self.pow_(&self.int(-1), &nm1),
                self.pow_(&self.sf1(Func::Factorial, &nm1), &self.int(-1)),
                self.pow_(&self.unpolarify_(&z), &nm1),
            ]);
            return Some(self.sub_(&self.sf2(Func::Expint, nu, &z), &t));
        }
        // (exp(2*I*pi*nu*n) - 1)*z**(nu - 1)*gamma(1 - nu) + expint(nu, z)
        let e = self.exp1(&self.mul_(vec![self.int(2), i, pi, nu.clone(), n]));
        let t = self.mul_(vec![
            self.sub_(&e, &self.one()),
            self.pow_(&z, &self.sub_(nu, &self.one())),
            self.sf1(Func::Gamma, &self.sub_(&self.one(), nu)),
        ]);
        Some(self.a2(&t, &self.sf2(Func::Expint, nu, &z)))
    }
    fn expint_fdiff(&self, a: &[Expr], i: usize) -> Option<Expr> {
        let (nu, z) = (&a[0], &a[1]);
        match i {
            // -z**(nu - 1)*meijerg([], [1, 1], [0, 0, 1 - nu], [], z)
            0 => {
                let g = self.meijerg_(
                    vec![],
                    vec![self.one(), self.one()],
                    vec![self.zero(), self.zero(), self.sub_(&self.one(), nu)],
                    vec![],
                    z,
                );
                let p = self.pow_(z, &self.sub_(nu, &self.one()));
                Some(self.neg_(&self.m2(&p, &g)))
            }
            1 => Some(self.neg_(&self.sf2(Func::Expint, &self.sub_(nu, &self.one()), z))),
            _ => None,
        }
    }
    fn expint_expand_func(&self, e: &Expr, _a: &[Expr]) -> Option<Expr> {
        let r = self.rewrite_special_to(e, Func::Ei)?;
        let r = self.rewrite_deep_to(&r, Func::Expint).ok()?;
        (r != *e).then_some(r)
    }
}
