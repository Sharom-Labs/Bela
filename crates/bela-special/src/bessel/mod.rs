//! The Bessel-type functions of `sympy/functions/special/bessel.py`:
//! `besselj`, `bessely`, `besseli`, `besselk`, `hankel1`, `hankel2`, the
//! spherical `jn`, `yn`, `hn1`, `hn2`, the Airy functions and `marcumq`.
//! This module holds `BesselBase`'s `eval`, `fdiff`, assumptions,
//! `conjugate` and `is_meromorphic`; the submodules hold the rewrites,
//! `expand_func` and the series (`besselsimp` is simplify's,
//! `build/simplify/bessel.rs`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod airy;
pub mod expand;
pub mod marcumq;
pub mod rewrite;
pub mod series;

use super::util::*;
use crate::assume::{Fact, ask, fuzzy_not, fuzzy_or};
use crate::error::Result;
use crate::expr::{Expr, Func, Special};

pub(crate) use series::bessel_aseries;

fn is(e: &Expr, f: Fact) -> Option<bool> {
    ask(e, f)
}

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// `BesselBase._a` and `_b` of the cylindrical functions.
pub(super) fn ab(f: Func) -> (i64, i64) {
    match f {
        Func::Besseli => (-1, 1),
        Func::Besselk => (1, -1),
        _ => (1, 1),
    }
}

/// The spherical functions (`SphericalBesselBase`).
pub(super) fn is_spherical(f: Func) -> bool {
    matches!(f, Func::Jn | Func::Yn | Func::Hn1 | Func::Hn2)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BesselContextInternal {
    /// `I*oo` (`Mul(I, oo)`).
    fn bs_i_oo(&self, neg: bool) -> Expr;
    /// `cls.eval(nu, z)` of a Bessel function.
    fn eval_bessel(&self, f: Func, nu: &Expr, z: &Expr) -> Option<Expr>;
    /// The value at `z = 0` of `besselj` and `besseli`.
    fn ji_at_zero(&self, nu: &Expr) -> Option<Expr>;
    /// `besselj.eval` and `besseli.eval`.
    fn eval_besselji(&self, f: Func, nu: &Expr, z: &Expr) -> Option<Expr>;
    /// `bessely.eval`.
    fn eval_bessely(&self, nu: &Expr, z: &Expr) -> Option<Expr>;
    /// `besselk.eval`.
    fn eval_besselk(&self, nu: &Expr, z: &Expr) -> Option<Expr>;
    /// `jn.eval`.
    fn eval_jn(&self, nu: &Expr, z: &Expr) -> Option<Expr>;
    /// `fdiff(2)` of a Bessel function; `None` for the order.
    fn bessel_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr>;
    /// `_eval_is_<f>` of a Bessel function.
    fn bessel_fact(&self, f: Func, a: &[Expr], fact: Fact) -> Option<Option<bool>>;
    /// `BesselBase._eval_conjugate` (and the Hankel functions').
    fn bessel_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr>;
    /// `BesselBase._eval_is_meromorphic(x, a)`.
    fn bessel_is_meromorphic(
        &self,
        f: Func,
        args: &[Expr],
        x: &Expr,
        a: &Expr,
        z_merom: Option<bool>,
    ) -> Result<Option<bool>>;
}

impl BesselContextInternal for crate::Context {
    fn bs_i_oo(&self, neg: bool) -> Expr {
        let s = if neg {
            Special::NegativeInfinity
        } else {
            Special::Infinity
        };
        self.m2(&self.i_unit(), &self.special(s))
    }
    fn eval_bessel(&self, f: Func, nu: &Expr, z: &Expr) -> Option<Expr> {
        use Func as F;
        match f {
            F::Besselj | F::Besseli => self.eval_besselji(f, nu, z),
            F::Bessely => self.eval_bessely(nu, z),
            F::Besselk => self.eval_besselk(nu, z),
            F::Jn => self.eval_jn(nu, z),
            _ => None,
        }
    }
    fn ji_at_zero(&self, nu: &Expr) -> Option<Expr> {
        if t(nu, Fact::Zero) {
            return Some(self.one());
        }
        let renu = self.re_(nu);
        if (t(nu, Fact::Integer) && is(nu, Fact::Zero) == Some(false)) || t(&renu, Fact::Positive) {
            return Some(self.zero());
        }
        if t(&renu, Fact::Negative) && is(nu, Fact::Integer) != Some(true) {
            return Some(self.zoo());
        }
        if t(nu, Fact::Imaginary) {
            return Some(self.nan());
        }
        None
    }
    fn eval_besselji(&self, f: Func, nu: &Expr, z: &Expr) -> Option<Expr> {
        let j = f == Func::Besselj;
        if t(z, Fact::Zero) {
            if let Some(v) = self.ji_at_zero(nu) {
                return Some(v);
            }
        }
        if j {
            if is_oo(z) || is_neg_oo(z) {
                return Some(self.zero());
            }
        } else {
            let iz = self.im_(z);
            if is_oo(&iz) || is_neg_oo(&iz) {
                return Some(self.zero());
            }
            if is_oo(z) {
                return Some(z.clone());
            }
            if is_neg_oo(z) {
                let s = self.pow_(&self.int(-1), nu);
                return Some(self.m2(&s, &self.special(Special::Infinity)));
            }
        }
        if self.could_extract_minus_sign(z) {
            let mz = self.neg_(z);
            // (z)**nu*(-z)**(-nu)*f(nu, -z), multiplied left to right
            // These are Python ** operators, not Pow constructors. An
            // AccumBounds order has reflected priority and evaluates the
            // positive-base power to bounds via its __rpow__.
            let p = match self
                .py_pow(z, nu)
                .and_then(|a| self.py_pow(&mz, &self.neg_(nu)).map(|b| self.m2(&a, &b)))
            {
                Ok(value) => value,
                Err(error) => {
                    crate::build::func::raise_eval(error);
                    return None;
                }
            };
            return Some(self.m2(&p, &self.sf2(f, nu, &mz)));
        }
        let integer = t(nu, Fact::Integer);
        if integer {
            if self.could_extract_minus_sign(nu) {
                let mnu = self.neg_(nu);
                if j {
                    let s = self.pow_(&self.int(-1), &mnu);
                    return Some(self.m2(&s, &self.sf2(f, &mnu, z)));
                }
                return Some(self.sf2(f, &mnu, z));
            }
            if let Some(newz) = self.extract_multiplicatively(z, &self.i_unit()) {
                if !newz.is_zero() {
                    let i = self.i_unit();
                    return Some(if j {
                        self.m2(&self.pow_(&i, nu), &self.sf2(Func::Besseli, nu, &newz))
                    } else {
                        let p = self.pow_(&i, &self.neg_(nu));
                        self.m2(&p, &self.sf2(Func::Besselj, nu, &self.neg_(&newz)))
                    });
                }
            }
            let newz = self.unpolarify_with(z, false);
            if newz != *z {
                return Some(self.sf2(f, nu, &newz));
            }
        } else {
            let (newz, n) = self.extract_branch_factor(z, false);
            if !n.is_zero() {
                let e = self.exp1(&self.mul_(vec![
                    self.int(2),
                    n,
                    self.pi_(),
                    nu.clone(),
                    self.i_unit(),
                ]));
                return Some(self.m2(&e, &self.sf2(f, nu, &newz)));
            }
        }
        let nnu = self.unpolarify_with(nu, false);
        (nnu != *nu).then(|| self.sf2(f, &nnu, z))
    }
    fn eval_bessely(&self, nu: &Expr, z: &Expr) -> Option<Expr> {
        if t(z, Fact::Zero) {
            let renu = self.re_(nu);
            if t(nu, Fact::Zero) {
                return Some(self.special(Special::NegativeInfinity));
            }
            match is(&renu, Fact::Zero) {
                Some(false) => return Some(self.zoo()),
                Some(true) => return Some(self.nan()),
                None => {}
            }
        }
        if is_oo(z) || is_neg_oo(z) {
            return Some(self.zero());
        }
        for neg in [false, true] {
            if *z == self.bs_i_oo(neg) {
                // exp(±I*pi*(nu + 1)/2)*oo
                let a = self.div_(
                    &self.mul_(vec![self.i_unit(), self.pi_(), self.a2(nu, &self.one())]),
                    &self.int(2),
                );
                let a = if neg { self.neg_(&a) } else { a };
                return Some(self.m2(&self.exp1(&a), &self.special(Special::Infinity)));
            }
        }
        if t(nu, Fact::Integer) && self.could_extract_minus_sign(nu) {
            let mnu = self.neg_(nu);
            let s = self.pow_(&self.int(-1), &mnu);
            return Some(self.m2(&s, &self.sf2(Func::Bessely, &mnu, z)));
        }
        None
    }
    fn eval_besselk(&self, nu: &Expr, z: &Expr) -> Option<Expr> {
        if t(z, Fact::Zero) {
            let renu = self.re_(nu);
            if t(nu, Fact::Zero) {
                return Some(self.special(Special::Infinity));
            }
            match is(&renu, Fact::Zero) {
                Some(false) => return Some(self.zoo()),
                Some(true) => return Some(self.nan()),
                None => {}
            }
        }
        if is_oo(z) || *z == self.bs_i_oo(false) || *z == self.bs_i_oo(true) {
            return Some(self.zero());
        }
        if t(nu, Fact::Integer) && self.could_extract_minus_sign(nu) {
            return Some(self.sf2(Func::Besselk, &self.neg_(nu), z));
        }
        None
    }
    fn eval_jn(&self, nu: &Expr, z: &Expr) -> Option<Expr> {
        if t(z, Fact::Zero) {
            if t(nu, Fact::Zero) {
                return Some(self.one());
            }
            if t(nu, Fact::Integer) {
                return Some(if t(nu, Fact::Positive) {
                    self.zero()
                } else {
                    self.zoo()
                });
            }
        }
        if is_oo(z) || is_neg_oo(z) {
            return Some(self.zero());
        }
        None
    }
    fn bessel_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr> {
        if i != 1 {
            return None;
        }
        let (nu, z) = (&a[0], &a[1]);
        let m1 = self.sf2(f, &self.sub_(nu, &self.one()), z);
        if is_spherical(f) {
            // f(nu - 1, z) - self*(nu + 1)/z
            let r = self.div_(&self.m2(e, &self.a2(nu, &self.one())), z);
            return Some(self.sub_(&m1, &r));
        }
        let p1 = self.sf2(f, &self.a2(nu, &self.one()), z);
        let (aa, bb) = ab(f);
        // _b/2*f(nu - 1, z) - _a/2*f(nu + 1, z)
        Some(self.sub_(
            &self.m2(&self.ratq(bb, 2), &m1),
            &self.m2(&self.ratq(aa, 2), &p1),
        ))
    }
    fn bessel_fact(&self, f: Func, a: &[Expr], fact: Fact) -> Option<Option<bool>> {
        use Func as F;
        if fact != Fact::ExtendedReal {
            return None;
        }
        let (nu, z) = (&a[0], &a[1]);
        let zf = match f {
            F::Besselj | F::Besseli => Fact::ExtendedReal,
            F::Bessely | F::Besselk => Fact::Positive,
            _ => return None,
        };
        Some((t(nu, Fact::Integer) && t(z, zf)).then_some(true))
    }
    fn bessel_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        let (nu, z) = (&a[0], &a[1]);
        if is(z, Fact::ExtendedNegative) != Some(false) {
            return None;
        }
        let g = match f {
            Func::Hankel1 => Func::Hankel2,
            Func::Hankel2 => Func::Hankel1,
            f => f,
        };
        Some(self.sf2(g, &self.conjugate_(nu), &self.conjugate_(z)))
    }
    fn bessel_is_meromorphic(
        &self,
        f: Func,
        args: &[Expr],
        x: &Expr,
        a: &Expr,
        z_merom: Option<bool>,
    ) -> Result<Option<bool>> {
        let (nu, z) = (&args[0], &args[1]);
        if self.has_free(nu, x) {
            return Ok(Some(false));
        }
        if z_merom != Some(true) {
            return Ok(None);
        }
        let z0 = self.subs1(z, x, a)?;
        if t(nu, Fact::Integer) {
            let first = matches!(
                f,
                Func::Besselj | Func::Besseli | Func::Hn1 | Func::Hn2 | Func::Jn | Func::Yn
            );
            if first || is(nu, Fact::Zero) != Some(true) {
                return Ok(fuzzy_not(is(&z0, Fact::Infinite)));
            }
        }
        Ok(fuzzy_not(fuzzy_or([
            is(&z0, Fact::Zero),
            is(&z0, Fact::Infinite),
        ])))
    }
}
