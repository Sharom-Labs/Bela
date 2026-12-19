//! The Airy functions `airyai`, `airybi`, `airyaiprime` and `airybiprime`:
//! `eval`, `fdiff`, `taylor_term`, the rewrites in terms of `besselj`,
//! `besseli` and `hyper`, `expand_func` and `as_real_imag`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::util::*;
use crate::assume::{Fact, ask};
use crate::build::matching::mget;
use crate::error::Result;
use crate::expr::{Expr, Func};

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BesselAiryContextInternal {
    /// `3**p` for a rational exponent `p/q`.
    fn bs_three_pow(&self, p: i64, q: i64) -> Expr;
    /// `gamma(p/q)`.
    fn bs_gamma_q(&self, p: i64, q: i64) -> Expr;
    /// The value of an Airy function at 0.
    fn airy_at_zero(&self, f: Func) -> Expr;
    /// `cls.eval(arg)` of an Airy function.
    fn eval_airy(&self, f: Func, z: &Expr) -> Option<Expr>;
    /// `fdiff(1)` of an Airy function.
    fn airy_fdiff(&self, f: Func, z: &Expr, i: usize) -> Option<Expr>;
    /// `airyai.taylor_term(n, x)` and `airybi.taylor_term(n, x)`.
    fn airy_taylor_term(&self, f: Func, n: i64, x: &Expr) -> Option<Expr>;
    /// The rules of the Airy functions for `besselj`, `besseli` and
    /// `hyper`.
    fn airy_rewrite(&self, f: Func, z: &Expr, g: Func) -> Option<Expr>;
    /// `_eval_rewrite_as_hyper` of an Airy function.
    fn airy_as_hyper(&self, f: Func, z: &Expr) -> Expr;
    /// `_eval_expand_func` of an Airy function: the transformation of
    /// `c*(d*z**n)**m` with `3*m` an integer.
    fn airy_expand_func(&self, f: Func, arg: &Expr) -> Result<Option<Expr>>;
    /// `AiryBase.as_real_imag()`: `((f(z) + f(zc))/2, I*(f(zc) - f(z))/2)`.
    fn airy_as_real_imag(&self, f: Func, z: &Expr) -> (Expr, Expr);
}

impl BesselAiryContextInternal for crate::Context {
    fn bs_three_pow(&self, p: i64, q: i64) -> Expr {
        self.pow_(&self.int(3), &self.ratq(p, q))
    }
    fn bs_gamma_q(&self, p: i64, q: i64) -> Expr {
        self.sf1(Func::Gamma, &self.ratq(p, q))
    }
    fn airy_at_zero(&self, f: Func) -> Expr {
        let one = self.one();
        match f {
            // 1/(3**(2/3)*gamma(2/3))
            Func::Airyai => self.div_(
                &one,
                &self.m2(&self.bs_three_pow(2, 3), &self.bs_gamma_q(2, 3)),
            ),
            Func::Airybi => self.div_(
                &one,
                &self.m2(&self.bs_three_pow(1, 6), &self.bs_gamma_q(2, 3)),
            ),
            Func::Airyaiprime => self.div_(
                &self.int(-1),
                &self.m2(&self.bs_three_pow(1, 3), &self.bs_gamma_q(1, 3)),
            ),
            _ => self.div_(&self.bs_three_pow(1, 6), &self.bs_gamma_q(1, 3)),
        }
    }
    fn eval_airy(&self, f: Func, z: &Expr) -> Option<Expr> {
        if is_nan(z) {
            return Some(self.nan());
        }
        if is_oo(z) {
            return Some(match f {
                Func::Airybi | Func::Airybiprime => z.clone(),
                _ => self.zero(),
            });
        }
        if is_neg_oo(z) && f != Func::Airyaiprime {
            return Some(self.zero());
        }
        t(z, Fact::Zero).then(|| self.airy_at_zero(f))
    }
    fn airy_fdiff(&self, f: Func, z: &Expr, i: usize) -> Option<Expr> {
        if i != 0 {
            return None;
        }
        Some(match f {
            Func::Airyai => self.sf1(Func::Airyaiprime, z),
            Func::Airybi => self.sf1(Func::Airybiprime, z),
            Func::Airyaiprime => self.m2(z, &self.sf1(Func::Airyai, z)),
            _ => self.m2(z, &self.sf1(Func::Airybi, z)),
        })
    }
    fn airy_taylor_term(&self, f: Func, n: i64, x: &Expr) -> Option<Expr> {
        if matches!(f, Func::Airyaiprime | Func::Airybiprime) {
            // Expr.taylor_term: the n-th derivative at 0
            let d = self.new_dummy(Some("x"), &[]);
            let mut e = self.sf1(f, &d);
            for _ in 0..n {
                e = self.diff1(&e, &d).ok()?;
            }
            let v = self.subs1(&e, &d, &self.zero()).ok()?;
            let xn = self.m2(&v, &self.pow_(x, &self.int(n)));
            return Some(self.div_(&xn, &self.fact_int(n)));
        }
        if !matches!(f, Func::Airyai | Func::Airybi) {
            return None;
        }
        if n < 0 {
            return Some(self.zero());
        }
        let pi = self.pi_();
        let n1 = self.int(n + 1);
        let g = self.sf1(Func::Gamma, &self.div_(&n1, &self.int(3)));
        let s = self.sf1(Func::Sin, &self.m2(&self.m2(&self.ratq(2, 3), &pi), &n1));
        let (pre, s) = if f == Func::Airyai {
            (self.m2(&self.bs_three_pow(2, 3), &pi), s)
        } else {
            (
                self.m2(&self.bs_three_pow(1, 6), &pi),
                self.sf1(Func::Abs, &s),
            )
        };
        let c = self.m2(&self.m2(&self.div_(&self.one(), &pre), &g), &s);
        let c = self.div_(&c, &self.fact_int(n));
        let xn = self.pow_(&self.m2(&self.bs_three_pow(1, 3), x), &self.int(n));
        Some(self.m2(&c, &xn))
    }
    fn airy_rewrite(&self, f: Func, z: &Expr, g: Func) -> Option<Expr> {
        use Func as F;
        let ot = self.ratq(1, 3);
        let tt = self.ratq(2, 3);
        let three_half = self.ratq(3, 2);
        let bj = |nu: &Expr, a: &Expr| self.sf2(F::Besselj, nu, a);
        let bi = |nu: &Expr, a: &Expr| self.sf2(F::Besseli, nu, a);
        let mot = self.neg_(&ot);
        let mtt = self.neg_(&tt);
        let re_neg = || t(&self.re_(z), Fact::Negative);
        let re_pos = t(&self.re_(z), Fact::Positive);
        let sqrt3 = self.sqrt1(&self.int(3));
        Some(match (f, g) {
            (F::Airyai, F::Besselj) => {
                let a = self.m2(&tt, &self.pow_(&self.neg_(z), &three_half));
                if !re_neg() {
                    return None;
                }
                let s = self.a2(&bj(&mot, &a), &bj(&ot, &a));
                self.m2(&self.m2(&ot, &self.sqrt1(&self.neg_(z))), &s)
            }
            (F::Airybi, F::Besselj) => {
                let a = self.m2(&tt, &self.pow_(&self.neg_(z), &three_half));
                if !re_neg() {
                    return None;
                }
                let s = self.sub_(&bj(&mot, &a), &bj(&ot, &a));
                self.m2(&self.sqrt1(&self.div_(&self.neg_(z), &self.int(3))), &s)
            }
            (F::Airyaiprime, F::Besselj) => {
                let a = self.m2(&tt, &self.pow_(&self.neg_(z), &three_half));
                if !re_neg() {
                    return None;
                }
                let s = self.sub_(&bj(&mtt, &a), &bj(&tt, &a));
                self.m2(&self.div_(z, &self.int(3)), &s)
            }
            (F::Airybiprime, F::Besselj) => {
                let a = self.m2(&tt, &self.pow_(&self.neg_(z), &three_half));
                if !re_neg() {
                    return None;
                }
                let s = self.a2(&bj(&mtt, &a), &bj(&tt, &a));
                self.m2(&self.div_(&self.neg_(z), &sqrt3), &s)
            }
            (F::Airyai | F::Airybi, F::Besseli) => {
                let a = self.pow_(z, &three_half);
                let ta = self.m2(&tt, &a);
                if re_pos {
                    let (l, r) = (bi(&mot, &ta), bi(&ot, &ta));
                    if f == F::Airyai {
                        self.m2(&self.m2(&ot, &self.sqrt1(z)), &self.sub_(&l, &r))
                    } else {
                        self.m2(&self.div_(&self.sqrt1(z), &sqrt3), &self.a2(&l, &r))
                    }
                } else {
                    let b = self.m2(&self.pow_(&a, &ot), &bi(&mot, &ta));
                    let c = self.m2(&self.m2(z, &self.pow_(&a, &mot)), &bi(&ot, &ta));
                    if f == F::Airyai {
                        self.m2(&ot, &self.sub_(&b, &c))
                    } else {
                        self.m2(&self.sqrt1(&ot), &self.a2(&b, &c))
                    }
                }
            }
            (F::Airyaiprime | F::Airybiprime, F::Besseli) => {
                let ap = self.pow_(z, &three_half);
                if re_pos {
                    let a = self.m2(&tt, &ap);
                    if f == F::Airyaiprime {
                        let s = self.sub_(&bi(&tt, &a), &bi(&mtt, &a));
                        self.m2(&self.div_(z, &self.int(3)), &s)
                    } else {
                        let s = self.a2(&bi(&mtt, &a), &bi(&tt, &a));
                        self.m2(&self.div_(z, &sqrt3), &s)
                    }
                } else {
                    let ta = self.m2(&tt, &ap);
                    let b = self.pow_(&ap, &tt);
                    let c = self.pow_(&ap, &mtt);
                    let z2c = self.m2(&self.sqr(z), &c);
                    if f == F::Airyaiprime {
                        // DLMF 9.6.3: both Bessel orders are ±2/3.
                        // The generic branch must agree with the positive-real one.
                        let s =
                            self.sub_(&self.m2(&z2c, &bi(&tt, &ta)), &self.m2(&b, &bi(&mtt, &ta)));
                        self.m2(&ot, &s)
                    } else {
                        let s =
                            self.a2(&self.m2(&b, &bi(&mtt, &ta)), &self.m2(&z2c, &bi(&tt, &ta)));
                        self.m2(&self.sqrt1(&ot), &s)
                    }
                }
            }
            (_, F::Hyper) => self.airy_as_hyper(f, z),
            _ => return None,
        })
    }
    fn airy_as_hyper(&self, f: Func, z: &Expr) -> Expr {
        use Func as F;
        let one = self.one();
        let z39 = self.div_(&self.pow_(z, &self.int(3)), &self.int(9));
        let h = |b: Expr| self.hyper_(vec![], vec![b], &z39);
        let g13 = self.bs_gamma_q(1, 3);
        let g23 = self.bs_gamma_q(2, 3);
        let r3 = self.bs_three_pow(1, 3);
        let r6 = self.bs_three_pow(1, 6);
        let (pf1, pf2, b1, b2, minus) = match f {
            F::Airyai => (
                self.div_(&one, &self.m2(&self.bs_three_pow(2, 3), &g23)),
                self.div_(z, &self.m2(&r3, &g13)),
                self.ratq(2, 3),
                self.ratq(4, 3),
                true,
            ),
            F::Airybi => (
                self.div_(&one, &self.m2(&r6, &g23)),
                self.div_(&self.m2(z, &r6), &g13),
                self.ratq(2, 3),
                self.ratq(4, 3),
                false,
            ),
            F::Airyaiprime => (
                self.div_(
                    &self.sqr(z),
                    &self.m2(&self.m2(&self.int(2), &self.bs_three_pow(2, 3)), &g23),
                ),
                self.div_(&one, &self.m2(&r3, &g13)),
                self.ratq(5, 3),
                self.ratq(1, 3),
                true,
            ),
            _ => (
                self.div_(&self.sqr(z), &self.m2(&self.m2(&self.int(2), &r6), &g23)),
                self.div_(&r6, &g13),
                self.ratq(5, 3),
                self.ratq(1, 3),
                false,
            ),
        };
        let l = self.m2(&pf1, &h(b1));
        let r = self.m2(&pf2, &h(b2));
        if minus {
            self.sub_(&l, &r)
        } else {
            self.a2(&l, &r)
        }
    }
    fn airy_expand_func(&self, f: Func, arg: &Expr) -> Result<Option<Expr>> {
        use Func as F;
        let syms = self.free_symbols(arg);
        if syms.len() != 1 {
            return Ok(None);
        }
        let z = syms.into_iter().next().expect("one symbol");
        let ex = std::slice::from_ref(&z);
        let (wc, wd, wm, wn) = (
            self.mwild("c", ex)?,
            self.mwild("d", ex)?,
            self.mwild("m", ex)?,
            self.mwild("n", ex)?,
        );
        let pat = self.m2(&wc, &self.pow_(&self.m2(&wd, &self.pow_(&z, &wn)), &wm));
        let Some(mt) = self.pattern_match(arg, &pat, false)? else {
            return Ok(None);
        };
        let get = |w: &Expr| mget(&mt, w);
        let (Some(m), Some(c), Some(d), Some(n)) = (get(&wm), get(&wc), get(&wd), get(&wn)) else {
            return Ok(None);
        };
        if !t(&self.m2(&self.int(3), &m), Fact::Integer) {
            return Ok(None);
        }
        let dzn_m = self.pow_(&self.m2(&d, &self.pow_(&z, &n)), &m);
        let half = self.half();
        let sqrt3 = self.sqrt1(&self.int(3));
        let one = self.one();
        let prime = matches!(f, F::Airyaiprime | F::Airybiprime);
        let (newarg, pf) = if prime {
            let znm = self.pow_(&z, &self.m2(&n, &m));
            let num = self.m2(&self.pow_(&d, &m), &znm);
            let na = self.m2(&self.m2(&c, &self.pow_(&d, &m)), &znm);
            (na, self.div_(&num, &dzn_m))
        } else {
            let den = self.m2(&self.pow_(&d, &m), &self.pow_(&z, &self.m2(&m, &n)));
            let na = self.m2(
                &self.m2(&c, &self.pow_(&d, &m)),
                &self.pow_(&z, &self.m2(&m, &n)),
            );
            (na, self.div_(&dzn_m, &den))
        };
        let (fa, fb) = if prime {
            (F::Airyaiprime, F::Airybiprime)
        } else {
            (F::Airyai, F::Airybi)
        };
        let ai = self.sf1(fa, &newarg);
        let bi = self.sf1(fb, &newarg);
        let pp1 = self.a2(&pf, &one);
        let pm1 = self.sub_(&pf, &one);
        let inner = match f {
            // (pf + 1)*airyai - (pf - 1)/sqrt(3)*airybi
            F::Airyai => self.sub_(&self.m2(&pp1, &ai), &self.m2(&self.div_(&pm1, &sqrt3), &bi)),
            // sqrt(3)*(1 - pf)*airyai + (1 + pf)*airybi
            F::Airybi => self.a2(
                &self.m2(&self.m2(&sqrt3, &self.sub_(&one, &pf)), &ai),
                &self.m2(&self.a2(&one, &pf), &bi),
            ),
            // (pf + 1)*airyaiprime + (pf - 1)/sqrt(3)*airybiprime
            F::Airyaiprime => self.a2(&self.m2(&pp1, &ai), &self.m2(&self.div_(&pm1, &sqrt3), &bi)),
            // sqrt(3)*(pf - 1)*airyaiprime + (pf + 1)*airybiprime
            _ => self.a2(&self.m2(&self.m2(&sqrt3, &pm1), &ai), &self.m2(&pp1, &bi)),
        };
        Ok(Some(self.m2(&half, &inner)))
    }
    fn airy_as_real_imag(&self, f: Func, z: &Expr) -> (Expr, Expr) {
        let zc = self.conjugate_(z);
        let (a, b) = (self.sf1(f, z), self.sf1(f, &zc));
        let u = self.div_(&self.a2(&a, &b), &self.int(2));
        let v = self.div_(&self.m2(&self.i_unit(), &self.sub_(&b, &a)), &self.int(2));
        (u, v)
    }
}
