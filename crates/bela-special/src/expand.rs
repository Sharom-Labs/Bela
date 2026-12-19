//! `expand_func`: the `func` hint of `expand`, which calls each class's
//! `_eval_expand_func`. Among bela's classes those are `gamma`,
//! `polygamma`, `loggamma`, `binomial`, `beta`, `zeta` and the constants
//! `GoldenRatio` and `TribonacciConstant` (SymPy 1.14).
#[allow(unused_imports)]
use crate::prelude::*;

use num_rational::BigRational;
use num_traits::{Signed, Zero};

use crate::assume::facts;
use crate::expr::{Expr, Func, Node, Special};
use crate::gamma::{int_factorial, int_of, is_number_class};
use crate::number::{Integer, Number};
use crate::order::sympy_args;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ExpandContext {
    /// `binomial._eval_expand_func`.
    fn binomial_expand_func(&self, n: &Expr, k: &Expr) -> Option<Expr>;
}

impl ExpandContext for crate::Context {
    fn binomial_expand_func(&self, n: &Expr, k: &Expr) -> Option<Expr> {
        if is_number_class(n) {
            return Some(self.func_(Func::Binomial, vec![n.clone(), k.clone()]));
        }
        let d = self.sub_(n, k);
        let kk = if int_of(&d).is_some() { d } else { k.clone() };
        if let Some(kv) = int_of(&kk) {
            if kv.is_zero() {
                return Some(self.one());
            }
            if kv.is_negative() {
                return Some(self.zero());
            }
            // result *= n - k + i for i in 1..k; result / k!
            let m = kv.to_i64()?;
            let mut result = self.one();
            for i in 1..=m {
                let t = self.add_(vec![self.sub_(n, &kk), self.int(i)]);
                result = self.mul_(vec![result, t]);
            }
            return Some(self.div_(&result, &self.big(int_factorial(m as u64))));
        }
        Some(self.func_(Func::Binomial, vec![n.clone(), k.clone()]))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ExpandContextInternal {
    /// `gamma._eval_expand_func`.
    fn gamma_expand_func(&self, arg: &Expr) -> Expr;
    /// `polygamma._eval_expand_func`.
    fn polygamma_expand_func(&self, n: &Expr, z: &Expr) -> Option<Expr>;
    /// `loggamma._eval_expand_func`: of a rational `n + p/q`,
    /// `loggamma(p/q) - n*log(q)` and a sum of logarithms.
    fn loggamma_expand_func(&self, e: &Expr, z: &Expr) -> Option<Expr>;
    /// `zeta._eval_expand_func`.
    fn zeta_expand_func(&self, e: &Expr, s: &Expr, a: Option<&Expr>) -> Option<Expr>;
}

impl ExpandContextInternal for crate::Context {
    fn gamma_expand_func(&self, arg: &Expr) -> Expr {
        if let Some(Number::Rational(r)) = arg.as_number() {
            let (p, q) = (r.numer().to_big(), r.denom().to_big());
            if p.abs() > q {
                // gamma(x + n)._eval_expand_func().subs(x, p/q) with
                // n = p // q, which is gamma(x)*rf(x, n) at x = p/q.
                let n = num_integer::Integer::div_floor(&p, &q);
                let rest = &p - &n * &q;
                let x = self.number_rat(BigRational::new(rest, q));
                let g = self.func_(Func::Gamma, vec![x.clone()]);
                let rf = self.func_(Func::RisingFactorial, vec![x, self.big(n)]);
                return self.mul_(vec![g, rf]);
            }
        }
        if let Node::Add(_) = arg.node() {
            let (c, tail) = self.as_coeff_add(arg);
            let mut tail_terms = self.make_add_args(&tail);
            let mut coeff = c.expr(self);
            if let Some(Number::Rational(r)) = coeff.as_number().cloned() {
                // intpart = floor(coeff); tail = (coeff - intpart,) + tail
                let (p, q) = (r.numer().to_big(), r.denom().to_big());
                let ip = num_integer::Integer::div_floor(&p, &q);
                let frac = self.number_rat(BigRational::new(&p - &ip * &q, q));
                tail_terms.insert(0, frac);
                coeff = self.big(ip);
            }
            let tail = self.add_(tail_terms);
            let g = self.func_(Func::Gamma, vec![tail.clone()]);
            let rf = self.func_(Func::RisingFactorial, vec![tail, coeff]);
            return self.mul_(vec![g, rf]);
        }
        self.func_(Func::Gamma, vec![arg.clone()])
    }
    fn polygamma_expand_func(&self, n: &Expr, z: &Expr) -> Option<Expr> {
        let nonneg_int = int_of(n).filter(|v| !v.is_negative()).cloned();
        let mut z = z.clone();
        if let Some(nv) = &nonneg_int {
            match z.node() {
                Node::Add(_) => {
                    let coeff = sympy_args(&z)[0].clone();
                    if let Some(c) = int_of(&coeff).cloned() {
                        let e = self.neg_(&self.add_(vec![n.clone(), self.one()]));
                        let tail = if !c.is_negative() && !c.is_zero() {
                            let k = c.to_i64()?;
                            let terms = (1..=k)
                                .map(|i| self.pow_(&self.sub_(&z, &self.int(i)), &e))
                                .collect();
                            self.add_(terms)
                        } else {
                            let k = c.neg().to_i64()?;
                            let terms = (0..k)
                                .map(|i| self.pow_(&self.add_(vec![z.clone(), self.int(i)]), &e))
                                .collect();
                            self.neg_(&self.add_(terms))
                        };
                        // polygamma(n, z - coeff) + (-1)**n*factorial(n)*tail
                        let zc = self.sub_(&z, &coeff);
                        let pg = self.func_(Func::Polygamma, vec![n.clone(), zc]);
                        let s = self.pow_(&self.int(-1), n);
                        let f = self.func_(Func::Factorial, vec![n.clone()]);
                        let t = self.mul_(vec![self.mul_(vec![s, f]), tail]);
                        return Some(self.add_(vec![pg, t]));
                    }
                }
                Node::Mul(_) => {
                    // coeff, z = z.as_two_terms()
                    let args = sympy_args(&z);
                    let (coeff, rest) = if args.len() == 2 {
                        (args[0].clone(), args[1].clone())
                    } else {
                        (args[0].clone(), self.raw_mul(args[1..].to_vec()))
                    };
                    if let Some(c) = int_of(&coeff).filter(|c| !c.is_negative() && !c.is_zero()) {
                        let k = c.to_i64()?;
                        let tail: Vec<Expr> = (0..k)
                            .map(|i| {
                                let r = self.rat(Integer::from(i), c.clone());
                                let zi = self.add_(vec![rest.clone(), r]);
                                self.func_(Func::Polygamma, vec![n.clone(), zi])
                            })
                            .collect();
                        let sum = self.add_(tail);
                        return Some(if nv.is_zero() {
                            let l = self.func_(Func::Log, vec![coeff.clone()]);
                            self.add_(vec![self.div_(&sum, &coeff), l])
                        } else {
                            let p = self.pow_(&coeff, &self.add_(vec![n.clone(), self.one()]));
                            self.div_(&sum, &p)
                        });
                    }
                    // z *= coeff
                    z = self.mul_(vec![rest, coeff]);
                }
                _ => {}
            }
        }
        if n.is_zero() {
            match z.as_number() {
                Some(Number::Rational(r)) => {
                    return self.digamma_rational(r.numer(), r.denom().to_i64()?);
                }
                Some(Number::Integer(i)) => return self.digamma_rational(i, 1),
                _ => {}
            }
        }
        if int_of(n).is_some_and(|v| v.to_i64() == Some(-1)) {
            let lg = self.func_(Func::LogGamma, vec![z.clone()]);
            let two_pi = self.mul_(vec![self.int(2), self.special(Special::Pi)]);
            let l = self.div_(&self.func_(Func::Log, vec![two_pi]), &self.int(2));
            return Some(self.sub_(&lg, &l));
        }
        let fnn = facts(n);
        if fnn.integer() == Some(false) || fnn.nonnegative() == Some(false) {
            // (Subs(Derivative(zeta(s, z), s), s, n + 1)
            //     + (S.EulerGamma + digamma(-n))*zeta(n + 1, z)) / gamma(-n)
            let s = self.dummy(Some("s"), &[], None).ok()?;
            let n1 = self.add_(vec![n.clone(), self.one()]);
            let zs = self.func_(Func::Zeta, vec![s.clone(), z.clone()]);
            let dzt = self.subs_(&self.diff1(&zs, &s).ok()?, &s, &n1).ok()?;
            let dg = self.func_(Func::Polygamma, vec![self.zero(), self.neg_(n)]);
            let c = self.add_(vec![self.special(Special::EulerGamma), dg]);
            let t = self.mul_(vec![c, self.func_(Func::Zeta, vec![n1, z.clone()])]);
            let g = self.func_(Func::Gamma, vec![self.neg_(n)]);
            return Some(self.div_(&self.add_(vec![dzt, t]), &g));
        }
        Some(self.func_(Func::Polygamma, vec![n.clone(), z]))
    }
    fn loggamma_expand_func(&self, e: &Expr, z: &Expr) -> Option<Expr> {
        if let Some(Number::Rational(r)) = z.as_number() {
            let (p, q) = (r.numer().to_big(), r.denom().to_big());
            let n = num_integer::Integer::div_floor(&p, &q);
            let p = &p - &n * &q;
            if p.is_positive() && p < q {
                let lg = self.func_(
                    Func::LogGamma,
                    vec![self.number_rat(BigRational::new(p.clone(), q.clone()))],
                );
                if n.is_zero() {
                    return Some(lg);
                }
                let (ne, pe, qe) = (self.big(n.clone()), self.big(p), self.big(q));
                let k = self.dummy(Some("k"), &[], None).ok()?;
                // loggamma(p / q) - n*log(q)
                let base = self.sub_(
                    &lg,
                    &self.mul_(vec![ne.clone(), self.func_(Func::Log, vec![qe.clone()])]),
                );
                let sum = |term: Expr, hi: Expr| -> Option<Expr> {
                    let lim = self.tuple_(vec![k.clone(), self.one(), hi]);
                    let l = self.func_(Func::Log, vec![term]);
                    self.limits_new_(crate::expr::Compound::Sum, &l, vec![lim], 1)
                        .ok()
                };
                return Some(if n.is_positive() {
                    // + Sum(log((k - 1)*q + p), (k, 1, n))
                    let t = self.add_(vec![self.mul_(vec![self.sub_(&k, &self.one()), qe]), pe]);
                    self.add_(vec![base, sum(t, ne)?])
                } else {
                    // + pi*I*n - Sum(log(k*q - p), (k, 1, -n))
                    let ipn = self.mul_(vec![
                        self.special(Special::Pi),
                        self.imaginary_unit(),
                        ne.clone(),
                    ]);
                    let t = self.sub_(&self.mul_(vec![k.clone(), qe]), &pe);
                    let s = sum(t, self.neg_(&ne))?;
                    self.sub_(&self.add_(vec![base, ipn]), &s)
                });
            }
        }
        Some(e.clone())
    }
    fn zeta_expand_func(&self, e: &Expr, s: &Expr, a: Option<&Expr>) -> Option<Expr> {
        let one = self.one();
        let a = a.unwrap_or(&one);
        let fa = facts(a);
        if fa.integer() == Some(true) {
            if fa.positive() == Some(true) {
                // zeta(s) - harmonic(a - 1, s)
                let h = self.func_(Func::Harmonic, vec![self.sub_(a, &one), s.clone()]);
                let z = self.func_(Func::Zeta, vec![s.clone()]);
                return Some(self.sub_(&z, &h));
            }
            let fs = facts(s);
            if fa.nonpositive() == Some(true)
                && (fs.integer() == Some(false) || fs.nonpositive() == Some(false))
            {
                return Some(self.nan());
            }
        }
        Some(e.clone())
    }
}
