//! `polylog`, `lerchphi`, `dirichlet_eta` and `stieltjes`
//! (`sympy/functions/special/zeta_functions.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::polar::has_polar;
use super::util::*;
use crate::assume::facts;
use crate::expr::{Expr, Func, Node, Special};
use crate::traverse::post_order;

/// `e.has(zeta)`.
fn has_zeta(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|x| matches!(x.node(), Node::Func(Func::Zeta, _)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ZetaContextInternal {
    /// `_dilogtable()[z]`.
    fn dilog_table(&self, z: &Expr) -> Option<Expr>;
    /// `polylog.eval(s, z)`.
    fn eval_polylog(&self, s: &Expr, z: &Expr) -> Option<Expr>;
    /// `dirichlet_eta.eval(s, a)`.
    fn eval_dirichlet_eta(&self, s: &Expr, a: Option<&Expr>) -> Option<Expr>;
    /// `stieltjes.eval(n, a)`.
    fn eval_stieltjes(&self, n: &Expr, a: Option<&Expr>) -> Option<Expr>;
    /// `fdiff` of `polylog` and `lerchphi` (`dirichlet_eta` and
    /// `stieltjes` have none).
    fn zeta_fdiff(&self, f: Func, a: &[Expr], i: usize) -> Option<Expr>;
    /// `riemann_xi.eval(s)`.
    fn eval_riemann_xi(&self, s: &Expr) -> Option<Expr>;
    /// `polylog` has no `_eval_conjugate`.
    fn polylog_conjugate(&self, _a: &[Expr]) -> Option<Expr>;
    /// `polylog._eval_expand_func`.
    fn polylog_expand_func(&self, e: &Expr, a: &[Expr]) -> Option<Expr>;
    /// `lerchphi._eval_expand_func`.
    fn lerchphi_expand_func(&self, e: &Expr, args: &[Expr]) -> Option<Expr>;
}

impl ZetaContextInternal for crate::Context {
    fn dilog_table(&self, z: &Expr) -> Option<Expr> {
        let i = self.i_unit();
        let pi2 = self.sqr(&self.pi_());
        let l2 = self.log1(&self.int(2));
        let s5 = self.sqrt1(&self.int(5));
        let cat = self.special(Special::Catalan);
        let one = self.one();
        let h = |e: &Expr| self.div_(e, &self.int(2));
        let s5m1_2 = h(&self.sub_(&s5, &one));
        let s5p1_2 = h(&self.a2(&s5, &one));
        let lg_m = self.log1(&s5m1_2);
        let lg_p = self.log1(&s5p1_2);
        let pi2q = |p: i64, q: i64| self.m2(&self.ratq(p, q), &pi2);
        let table: Vec<(Expr, Expr)> = vec![
            (self.half(), self.sub_(&pi2q(1, 12), &h(&self.sqr(&l2)))),
            (
                self.int(2),
                self.sub_(
                    &pi2q(1, 4),
                    &self.mul_(vec![i.clone(), self.pi_(), l2.clone()]),
                ),
            ),
            (
                self.neg_(&s5m1_2),
                self.a2(&pi2q(-1, 15), &h(&self.sqr(&lg_m))),
            ),
            (
                self.neg_(&s5p1_2),
                self.sub_(&pi2q(-1, 10), &self.sqr(&lg_p)),
            ),
            (
                h(&self.sub_(&self.int(3), &s5)),
                self.sub_(&pi2q(1, 15), &self.sqr(&lg_m)),
            ),
            (s5m1_2.clone(), self.sub_(&pi2q(1, 10), &self.sqr(&lg_m))),
            (i.clone(), self.sub_(&self.m2(&i, &cat), &pi2q(1, 48))),
            (
                self.neg_(&i),
                self.sub_(&self.neg_(&self.m2(&i, &cat)), &pi2q(1, 48)),
            ),
            (
                self.sub_(&one, &i),
                self.add_(vec![
                    pi2q(1, 16),
                    self.neg_(&self.m2(&i, &cat)),
                    self.neg_(&self.mul_(vec![self.pi_(), i.clone(), self.ratq(1, 4), l2.clone()])),
                ]),
            ),
            (
                self.a2(&one, &i),
                self.add_(vec![
                    pi2q(1, 16),
                    self.m2(&i, &cat),
                    self.mul_(vec![self.pi_(), i.clone(), self.ratq(1, 4), l2.clone()]),
                ]),
            ),
            (
                h(&self.sub_(&one, &i)),
                self.add_(vec![
                    self.neg_(&self.div_(&self.sqr(&l2), &self.int(8))),
                    self.div_(
                        &self.mul_(vec![self.pi_(), i.clone(), l2.clone()]),
                        &self.int(8),
                    ),
                    pi2q(5, 96),
                    self.neg_(&self.m2(&i, &cat)),
                ]),
            ),
        ];
        table.into_iter().find(|(k, _)| k == z).map(|(_, v)| v)
    }
    fn eval_polylog(&self, s: &Expr, z: &Expr) -> Option<Expr> {
        if crate::assume::is_number(z) {
            if is_int_one(z) {
                return Some(self.sf1(Func::Zeta, s));
            } else if is_int(z, -1) {
                return Some(self.neg_(&self.sf1(Func::DirichletEta, s)));
            } else if is_int_zero(z) {
                return Some(self.zero());
            } else if is_int(s, 2) {
                if let Some(v) = self.dilog_table(z) {
                    return Some(v);
                }
            }
        }
        if facts(z).zero() == Some(true) {
            return Some(self.zero());
        }
        // An algebraic number, which `equals` may have to solve for.
        let algebraic = if crate::assume::is_number(z) {
            crate::ext::certified_sign::algebraic_zero(&self.sub_(z, &self.one()))
        } else {
            Err(())
        };
        let zone = match algebraic.map_or_else(
            |()| self.equals(z, &self.one()),
            |zero| match zero {
                Some(zero) => Ok(Some(zero)),
                None => self.equals(z, &self.one()),
            },
        ) {
            Ok(value) => value,
            // An unported numeric equality proof is an unknown answer, not
            // an exception from SymPy's algorithm. Real exceptions (including
            // the recursion limit) must still escape Function.eval.
            Err(error @ crate::Error::Unsupported(_))
                if !crate::recursion::is_recursion_error(&error) =>
            {
                None
            }
            Err(error) => {
                crate::build::func::raise_eval(error);
                return None;
            }
        };
        if zone == Some(true) {
            return Some(self.sf1(Func::Zeta, s));
        } else if zone == Some(false) {
            let one_m = self.sub_(&self.one(), z);
            if is_int_zero(s) {
                return Some(self.div_(z, &one_m));
            } else if is_int(s, -1) {
                return Some(self.div_(z, &self.sqr(&one_m)));
            }
            if facts(s).zero() == Some(true) {
                return Some(self.div_(z, &one_m));
            }
        }
        if has_polar(z) {
            let le1 =
                facts(&self.sub_(&self.one(), &self.sf1(Func::Abs, z))).nonnegative() == Some(true);
            if zone == Some(true) || le1 {
                return Some(self.sf2(Func::Polylog, s, &self.unpolarify_(z)));
            }
        }
        None
    }
    fn eval_dirichlet_eta(&self, s: &Expr, a: Option<&Expr>) -> Option<Expr> {
        let two_pow = || self.pow_(&self.int(2), &self.sub_(&self.one(), s));
        match a {
            Some(a) if is_int_one(a) => Some(self.sf1(Func::DirichletEta, s)),
            None => {
                if is_int_one(s) {
                    return Some(self.log1(&self.int(2)));
                }
                let z = self.sf1(Func::Zeta, s);
                (!has_zeta(&z)).then(|| self.m2(&self.sub_(&self.one(), &two_pow()), &z))
            }
            Some(a) => {
                if is_int_one(s) {
                    // log(2) - digamma(a) + digamma((a+1)/2)
                    let d = |x: &Expr| self.sf2(Func::Polygamma, &self.zero(), x);
                    let a1 = self.div_(&self.a2(a, &self.one()), &self.int(2));
                    return Some(self.add_(vec![
                        self.log1(&self.int(2)),
                        self.neg_(&d(a)),
                        d(&a1),
                    ]));
                }
                let z1 = self.sf2(Func::Zeta, s, a);
                let a1 = self.div_(&self.a2(a, &self.one()), &self.int(2));
                let z2 = self.sf2(Func::Zeta, s, &a1);
                (!has_zeta(&z1) && !has_zeta(&z2))
                    .then(|| self.sub_(&z1, &self.m2(&two_pow(), &z2)))
            }
        }
    }
    fn eval_stieltjes(&self, n: &Expr, a: Option<&Expr>) -> Option<Expr> {
        if let Some(a) = a {
            if is_nan(a) {
                return Some(self.nan());
            }
            if is_integer_lit(a) && facts(a).nonpositive() == Some(true) {
                return Some(self.zoo());
            }
        }
        let a_default = a.is_none_or(is_int_one);
        if is_number_class(n) {
            if is_nan(n) {
                return Some(self.nan());
            } else if facts(n).negative() == Some(true) || !is_integer_lit(n) {
                return Some(self.zoo());
            } else if is_int_zero(n) && a_default {
                return Some(self.special(Special::EulerGamma));
            }
        }
        if facts(n).extended_negative() == Some(true) {
            return Some(self.zoo());
        }
        if facts(n).zero() == Some(true) && a_default {
            return Some(self.special(Special::EulerGamma));
        }
        if facts(n).integer() == Some(false) {
            return Some(self.zoo());
        }
        None
    }
    fn zeta_fdiff(&self, f: Func, a: &[Expr], i: usize) -> Option<Expr> {
        match (f, i) {
            // polylog(s - 1, z)/z
            (Func::Polylog, 1) => {
                let (s, z) = (&a[0], &a[1]);
                Some(self.div_(&self.sf2(Func::Polylog, &self.sub_(s, &self.one()), z), z))
            }
            (Func::Lerchphi, 2) => {
                // -s*lerchphi(z, s + 1, a)
                let (z, s, x) = (&a[0], &a[1], &a[2]);
                let l = self.sfn(
                    Func::Lerchphi,
                    &[z.clone(), self.a2(s, &self.one()), x.clone()],
                );
                Some(self.neg_(&self.m2(s, &l)))
            }
            (Func::Lerchphi, 0) => {
                // (lerchphi(z, s - 1, a) - a*lerchphi(z, s, a))/z
                let (z, s, x) = (&a[0], &a[1], &a[2]);
                let l1 = self.sfn(
                    Func::Lerchphi,
                    &[z.clone(), self.sub_(s, &self.one()), x.clone()],
                );
                let l0 = self.sfn(Func::Lerchphi, a);
                Some(self.div_(&self.sub_(&l1, &self.m2(x, &l0)), z))
            }
            _ => None,
        }
    }
    fn eval_riemann_xi(&self, s: &Expr) -> Option<Expr> {
        let z = self.sf1(Func::Zeta, s);
        if is_int_zero(s) || is_int_one(s) {
            return Some(self.half());
        }
        if crate::gamma::int_of(s).is_some_and(|k| k.is_negative() && k.is_even()) {
            // A trivial zero of zeta meets a pole of gamma(s/2), and the
            // product below would be nan. xi is entire with xi(s) = xi(1 - s).
            return Some(self.sf1(Func::RiemannXi, &self.sub_(&self.one(), s)));
        }
        if func_args(&z, Func::Zeta).is_some() {
            return None;
        }
        // s*(s - 1)*gamma(s/2)*z/(2*pi**(s/2))
        let s2 = self.div_(s, &self.int(2));
        let num = self.mul_(vec![
            s.clone(),
            self.sub_(s, &self.one()),
            self.sf1(Func::Gamma, &s2),
            z,
        ]);
        Some(self.div_(&num, &self.m2(&self.int(2), &self.pow_(&self.pi_(), &s2))))
    }
    fn polylog_conjugate(&self, _a: &[Expr]) -> Option<Expr> {
        None
    }
    fn polylog_expand_func(&self, e: &Expr, a: &[Expr]) -> Option<Expr> {
        let (s, z) = (&a[0], &a[1]);
        if is_int_one(s) {
            return Some(self.neg_(&self.log1(&self.sub_(&self.one(), z))));
        }
        let n = as_int(s).filter(|&n| n <= 0)?;
        let u = self.new_dummy(Some("u"), &[]);
        let one = self.one();
        let mut start = self.div_(&u, &self.sub_(&one, &u));
        for _ in 0..-n {
            start = self.m2(&u, &self.diff1(&start, &u).ok()?);
        }
        let r = self.subs1(&self.expand_mul_deep(&start), &u, z).ok()?;
        (r != *e).then_some(r)
    }
    fn lerchphi_expand_func(&self, e: &Expr, args: &[Expr]) -> Option<Expr> {
        let (z, s, a) = (&args[0], &args[1], &args[2]);
        let one = self.one();
        if is_int_one(z) {
            return Some(self.sf2(Func::Zeta, s, a));
        }
        if let Some(sn) = as_int(s).filter(|&n| n <= 0) {
            // sum of the coefficients of (t + a)**(-s), each times
            // (t*d/dt)**k (1/(1 - t))
            let t = self.new_dummy(Some("t"), &[]);
            let nn = -sn;
            let mut start = self.div_(&one, &self.sub_(&one, &t));
            let mut res = self.zero();
            let mut binom = num_bigint::BigInt::from(1);
            for j in 0..=nn {
                let c = self.m2(&self.big(binom.clone()), &self.pow_(a, &self.int(nn - j)));
                res = self.a2(&res, &self.m2(&c, &start));
                start = self.m2(&t, &self.diff1(&start, &t).ok()?);
                binom = binom * (nn - j) / (j + 1);
            }
            return self.subs1(&res, &t, z).ok();
        }
        if is_rational_lit(a) {
            let mut a = a.clone();
            let mut add = self.zero();
            let mut mul = one.clone();
            if facts(&self.sub_(&a, &one)).positive() == Some(true) {
                let mut n = as_int(&self.sf1(Func::Floor, &a))?;
                if self.int(n) == a {
                    n -= 1;
                }
                a = self.sub_(&a, &self.int(n));
                mul = self.pow_(z, &self.int(-n));
                add = self.add_(
                    (0..n)
                        .map(|k| {
                            let num = self.neg_(&self.pow_(z, &self.int(k - n)));
                            self.div_(&num, &self.pow_(&self.a2(&a, &self.int(k)), s))
                        })
                        .collect(),
                );
            } else if facts(&a).nonpositive() == Some(true) {
                let n = as_int(&self.sf1(Func::Floor, &self.neg_(&a)))? + 1;
                a = self.a2(&a, &self.int(n));
                mul = self.pow_(z, &self.int(n));
                add = self.add_(
                    (0..n)
                        .map(|k| {
                            let num = self.pow_(z, &self.int(n - 1 - k));
                            let d = self.sub_(&a, &self.int(k + 1));
                            self.div_(&num, &self.pow_(&d, s))
                        })
                        .collect(),
                );
            }
            let (m, n) = match a.as_number()? {
                crate::number::Number::Integer(i) => (i.to_i64()?, 1),
                crate::number::Number::Rational(r) => (r.numer().to_i64()?, r.denom().to_i64()?),
                _ => return None,
            };
            let zet = self.exp_polar_(&self.div_(
                &self.mul_(vec![self.int(2), self.pi_(), self.i_unit()]),
                &self.int(n),
            ));
            let root = self.pow_(z, &self.ratq(1, n));
            let up_zet = self.unpolarify_(&zet);
            let mut addargs = vec![];
            for k in 0..n {
                let arg = self.m2(&self.pow_(&zet, &self.int(k)), &root);
                let mut p = self.sf2(Func::Polylog, s, &arg);
                if let Some(pa) = func_args(&p, Func::Polylog) {
                    let pa = pa.to_vec();
                    if let Some(x) = self.polylog_expand_func(&p, &pa) {
                        p = x;
                    }
                }
                let d = self.pow_(
                    &self.m2(&self.pow_(&up_zet, &self.int(k)), &root),
                    &self.int(m),
                );
                addargs.push(self.div_(&p, &d));
            }
            let t = self.mul_(vec![
                mul,
                self.pow_(&self.int(n), &self.sub_(s, &one)),
                self.add_(addargs),
            ]);
            return Some(self.a2(&add, &t));
        }
        let i = self.i_unit();
        let pq = if is_int(z, -1) {
            Some((1, 2))
        } else if *z == i {
            Some((1, 4))
        } else if *z == self.neg_(&i) {
            Some((-1, 4))
        } else if let Some(x) = func_args(z, Func::Exp) {
            let r = self.div_(&x[0], &self.m2(&self.pi_(), &i));
            if is_rational_lit(&r) {
                let arg = self.div_(&x[0], &self.mul_(vec![self.int(2), self.pi_(), i.clone()]));
                match arg.as_number()? {
                    crate::number::Number::Integer(v) => Some((v.to_i64()?, 1)),
                    crate::number::Number::Rational(v) => {
                        Some((v.numer().to_i64()?, v.denom().to_i64()?))
                    }
                    _ => None,
                }
            } else {
                None
            }
        } else {
            None
        };
        if let Some((p, q)) = pq {
            let terms = (0..q)
                .map(|k| {
                    let e = self.exp1(&self.div_(
                        &self.mul_(vec![
                            self.int(2),
                            self.pi_(),
                            i.clone(),
                            self.int(k),
                            self.int(p),
                        ]),
                        &self.int(q),
                    ));
                    let zt = self.sf2(
                        Func::Zeta,
                        s,
                        &self.div_(&self.a2(&self.int(k), a), &self.int(q)),
                    );
                    self.m2(&self.div_(&e, &self.pow_(&self.int(q), s)), &zt)
                })
                .collect();
            return Some(self.add_(terms));
        }
        let _ = e;
        None
    }
}
