//! The parts of `sympy/functions/special/polynomials.py` built on `Sum`
//! and `hyper`: the `_eval_rewrite_as_Sum` methods, the derivatives of
//! `jacobi`, `gegenbauer` and `assoc_laguerre` in their parameters, and
//! `jacobi(n, a, b, 0)`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::assume::facts;
use crate::error::Error;
use crate::expr::{Compound, Expr, Func};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolynomialsSumsContext {
    /// `p._eval_rewrite_as_Sum(*args)` of an orthogonal polynomial `f`
    /// (also its `_eval_rewrite_as_polynomial`); `None` for the roots,
    /// which have none.
    fn orthopoly_as_sum(&self, f: Func, args: &[Expr]) -> Result<Option<Expr>>;
}

impl PolynomialsSumsContext for crate::Context {
    fn orthopoly_as_sum(&self, f: Func, args: &[Expr]) -> Result<Option<Expr>> {
        self.check_all(args)?;
        let one = self.one();
        let two = self.int(2);
        let neg1 = self.int(-1);
        let n = &args[0];
        let x = &args[args.len() - 1];
        let k = self.o_dummy_k()?;
        let zero = self.zero();
        let fact = |e: &Expr| self.o_f(Func::Factorial, &[e]);
        let rf = |p: &Expr, q: &Expr| self.o_f(Func::RisingFactorial, &[p, q]);
        let n2k = self.sub_(n, &self.o_mul(&two, &k));
        let two_x = self.o_mul(&two, x);
        let half_n = self.o_floor(&self.o_div(n, &two));
        Ok(Some(match f {
            Func::Jacobi => {
                // RF(-n, k) * RF(a + b + n + 1, k) * RF(a + k + 1, n - k)
                //     / factorial(k) * ((1 - x)/2)**k
                let (a, b) = (&args[1], &args[2]);
                self.o_check_index(n)?;
                let t = self.o_mul(
                    &rf(&self.neg_(n), &k),
                    &rf(&self.o_add(&self.o_add(&self.o_add(a, b), n), &one), &k),
                );
                let t = self.o_mul(
                    &t,
                    &rf(&self.o_add(&self.o_add(a, &k), &one), &self.sub_(n, &k)),
                );
                let w = self.o_pow(&self.o_div(&self.sub_(&one, x), &two), &k);
                let kern = self.o_mul(&self.o_div(&t, &fact(&k)), &w);
                let s = self.o_sum(&kern, &k, &zero, n)?;
                self.o_mul(&self.o_div(&one, &fact(n)), &s)
            }
            Func::Gegenbauer => {
                // (-1)**k * RF(a, n - k) * (2*x)**(n - 2*k)
                //     / (factorial(k) * factorial(n - 2*k))
                let a = &args[1];
                let t = self.o_mul(&self.o_pow(&neg1, &k), &rf(a, &self.sub_(n, &k)));
                let t = self.o_mul(&t, &self.o_pow(&two_x, &n2k));
                let kern = self.o_div(&t, &self.o_mul(&fact(&k), &fact(&n2k)));
                self.o_sum(&kern, &k, &zero, &half_n)?
            }
            Func::ChebyshevT => {
                // binomial(n, 2*k) * (x**2 - 1)**k * x**(n - 2*k)
                let b = self.o_f(Func::Binomial, &[n, &self.o_mul(&two, &k)]);
                let t = self.o_mul(&b, &self.o_pow(&self.sub_(&self.o_pow(x, &two), &one), &k));
                let kern = self.o_mul(&t, &self.o_pow(x, &n2k));
                self.o_sum(&kern, &k, &zero, &half_n)?
            }
            Func::ChebyshevU => {
                // (-1)**k * factorial(n - k) * (2*x)**(n - 2*k)
                //     / (factorial(k) * factorial(n - 2*k))
                let t = self.o_mul(&self.o_pow(&neg1, &k), &fact(&self.sub_(n, &k)));
                let t = self.o_mul(&t, &self.o_pow(&two_x, &n2k));
                let kern = self.o_div(&t, &self.o_mul(&fact(&k), &fact(&n2k)));
                self.o_sum(&kern, &k, &zero, &half_n)?
            }
            Func::Legendre => {
                // (-1)**k*binomial(n, k)**2*((1 + x)/2)**(n - k)*((1 - x)/2)**k
                let b = self.o_pow(&self.o_f(Func::Binomial, &[n, &k]), &two);
                let t = self.o_mul(&self.o_pow(&neg1, &k), &b);
                let p = self.o_div(&self.o_add(&one, x), &two);
                let t = self.o_mul(&t, &self.o_pow(&p, &self.sub_(n, &k)));
                let q = self.o_div(&self.sub_(&one, x), &two);
                let kern = self.o_mul(&t, &self.o_pow(&q, &k));
                self.o_sum(&kern, &k, &zero, n)?
            }
            Func::AssocLegendre => {
                // factorial(2*n - 2*k)/(2**n*factorial(n - k)*factorial(k)
                //     *factorial(n - 2*k - m))*(-1)**k*x**(n - m - 2*k)
                let m = &args[1];
                let k2 = self.o_mul(&two, &k);
                let num = fact(&self.sub_(&self.o_mul(&two, n), &k2));
                let den = self.o_mul(&self.o_pow(&two, n), &fact(&self.sub_(n, &k)));
                let den = self.o_mul(&den, &fact(&k));
                let den = self.o_mul(&den, &fact(&self.sub_(&n2k, m)));
                let t = self.o_mul(&self.o_div(&num, &den), &self.o_pow(&neg1, &k));
                let kern = self.o_mul(&t, &self.o_pow(x, &self.sub_(&self.sub_(n, m), &k2)));
                let hi = self.o_floor(&self.o_mul(&self.sub_(n, m), &self.half()));
                let s = self.o_sum(&kern, &k, &zero, &hi)?;
                // (1 - x**2)**(m/2) * Sum(...)
                let w = self.o_pow(&self.sub_(&one, &self.o_pow(x, &two)), &self.o_div(m, &two));
                self.o_mul(&w, &s)
            }
            Func::Hermite => {
                // (-1)**k / (factorial(k)*factorial(n - 2*k)) * (2*x)**(n - 2*k)
                let t = self.o_div(&self.o_pow(&neg1, &k), &self.o_mul(&fact(&k), &fact(&n2k)));
                let kern = self.o_mul(&t, &self.o_pow(&two_x, &n2k));
                let s = self.o_sum(&kern, &k, &zero, &half_n)?;
                self.o_mul(&fact(n), &s)
            }
            Func::HermiteProb => {
                // (-S.Half)**k * x**(n-2*k) / (factorial(k) * factorial(n-2*k))
                let t = self.o_mul(
                    &self.o_pow(&self.neg_(&self.half()), &k),
                    &self.o_pow(x, &n2k),
                );
                let kern = self.o_div(&t, &self.o_mul(&fact(&k), &fact(&n2k)));
                let s = self.o_sum(&kern, &k, &zero, &half_n)?;
                self.o_mul(&fact(n), &s)
            }
            Func::Laguerre => {
                let fact_n = facts(n);
                if fact_n.negative() == Some(true) {
                    // exp(x) * self._eval_rewrite_as_Sum(-n - 1, -x)
                    let m = self.sub_(&self.neg_(n), &one);
                    let r = self
                        .orthopoly_as_sum(f, &[m, self.neg_(x)])?
                        .expect("laguerre");
                    return Ok(Some(self.o_mul(&self.o_f(Func::Exp, &[x]), &r)));
                }
                if fact_n.integer() == Some(false) {
                    return Err(Error::InvalidArgument(
                        "Error: n should be an integer.".into(),
                    ));
                }
                // RF(-n, k) / factorial(k)**2 * x**k
                let t = self.o_div(&rf(&self.neg_(n), &k), &self.o_pow(&fact(&k), &two));
                let kern = self.o_mul(&t, &self.o_pow(x, &k));
                self.o_sum(&kern, &k, &zero, n)?
            }
            Func::AssocLaguerre => {
                // RF(-n, k) / (gamma(k + alpha + 1) * factorial(k)) * x**k
                let alpha = &args[1];
                self.o_check_index(n)?;
                let g = self.o_f(Func::Gamma, &[&self.o_add(&self.o_add(&k, alpha), &one)]);
                let t = self.o_div(&rf(&self.neg_(n), &k), &self.o_mul(&g, &fact(&k)));
                let kern = self.o_mul(&t, &self.o_pow(x, &k));
                let s = self.o_sum(&kern, &k, &zero, n)?;
                // gamma(n + alpha + 1) / factorial(n) * Sum(...)
                let g = self.o_f(Func::Gamma, &[&self.o_add(&self.o_add(n, alpha), &one)]);
                self.o_mul(&self.o_div(&g, &fact(n)), &s)
            }
            _ => return Ok(None),
        }))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolynomialsSumsContextInternal {
    /// `Sum(kern, (k, lo, hi))`, unevaluated.
    fn o_sum(&self, kern: &Expr, k: &Expr, lo: &Expr, hi: &Expr) -> Result<Expr>;
    /// `Dummy("k")`.
    fn o_dummy_k(&self) -> Result<Expr>;
    fn o_div(&self, a: &Expr, b: &Expr) -> Expr;
    /// `floor(e)`.
    fn o_floor(&self, e: &Expr) -> Expr;
    /// `jacobi(n, a, b, 0)` for a symbolic `n`:
    /// `2**(-n) * gamma(a + n + 1) / (gamma(a + 1) * factorial(n))
    /// * hyper([-b - n, -n], [a + 1], -1)`.
    fn jacobi_at_zero(&self, n: &Expr, a: &Expr, b: &Expr) -> Expr;
    /// The derivatives of `jacobi` in `a` (`i` 1) or `b` (2), of
    /// `gegenbauer` in `a` and of `assoc_laguerre` in `alpha` (1), as
    /// sums over `k` from 0 to `n - 1`.
    fn orthopoly_param_fdiff(&self, f: Func, args: &[Expr], i: usize) -> Result<Expr>;
    /// `ValueError("Error: n should be a non-negative integer.")` when `n`
    /// is negative or not an integer.
    fn o_check_index(&self, n: &Expr) -> Result<()>;
}

impl PolynomialsSumsContextInternal for crate::Context {
    fn o_sum(&self, kern: &Expr, k: &Expr, lo: &Expr, hi: &Expr) -> Result<Expr> {
        let lim = self.tuple_(vec![k.clone(), lo.clone(), hi.clone()]);
        self.limits_new_(Compound::Sum, kern, vec![lim], 1)
    }
    fn o_dummy_k(&self) -> Result<Expr> {
        self.dummy(Some("k"), &[], None)
    }
    fn o_div(&self, a: &Expr, b: &Expr) -> Expr {
        self.div_(a, b)
    }
    fn o_floor(&self, e: &Expr) -> Expr {
        self.func_(Func::Floor, vec![e.clone()])
    }
    fn jacobi_at_zero(&self, n: &Expr, a: &Expr, b: &Expr) -> Expr {
        let one = self.one();
        let t = self.o_pow(&self.int(2), &self.neg_(n));
        let g = self.o_f(Func::Gamma, &[&self.o_add(&self.o_add(a, n), &one)]);
        let t = self.o_mul(&t, &g);
        let d = self.o_mul(
            &self.o_f(Func::Gamma, &[&self.o_add(a, &one)]),
            &self.o_f(Func::Factorial, &[n]),
        );
        let t = self.o_div(&t, &d);
        let h = self.hyper_(
            vec![self.sub_(&self.neg_(b), n), self.neg_(n)],
            vec![self.o_add(a, &one)],
            &self.int(-1),
        );
        self.o_mul(&t, &h)
    }
    fn orthopoly_param_fdiff(&self, f: Func, args: &[Expr], i: usize) -> Result<Expr> {
        let one = self.one();
        let two = self.int(2);
        let k = self.o_dummy_k()?;
        let n = &args[0];
        let n1 = self.sub_(n, &one);
        let rf = |p: &Expr, q: &Expr| self.o_f(Func::RisingFactorial, &[p, q]);
        let kern = match f {
            Func::Jacobi => {
                let (a, b, x) = (&args[1], &args[2], &args[3]);
                let ab = self.o_add(a, b);
                // f1 = 1 / (a + b + n + k + 1)
                let s = self.o_add(&self.o_add(&self.o_add(&ab, n), &k), &one);
                let f1 = self.o_div(&one, &s);
                let nk = self.sub_(n, &k);
                // (a + b + 2*k + 1) * RF(c + k + 1, n - k)
                //     / ((n - k) * RF(a + b + k + 1, n - k)),
                // c = b for the derivative in a, a for b
                let c = if i == 1 { b } else { a };
                let num = self.o_mul(
                    &self.o_add(&self.o_add(&ab, &self.o_mul(&two, &k)), &one),
                    &rf(&self.o_add(&self.o_add(c, &k), &one), &nk),
                );
                let den = self.o_mul(&nk, &rf(&self.o_add(&self.o_add(&ab, &k), &one), &nk));
                let mut f2 = self.o_div(&num, &den);
                if i == 2 {
                    // (-1)**(n - k) * (...)
                    f2 = self.o_mul(&self.o_pow(&self.int(-1), &nk), &f2);
                }
                let jn = self.o_f(Func::Jacobi, &[n, a, b, x]);
                let jk = self.o_f(Func::Jacobi, &[&k, a, b, x]);
                self.o_mul(&f1, &self.o_add(&jn, &self.o_mul(&f2, &jk)))
            }
            Func::Gegenbauer => {
                let (a, x) = (&args[1], &args[2]);
                let a2 = self.o_mul(&two, a);
                let nk = self.sub_(n, &k);
                // 2 * (1 + (-1)**(n - k)) * (k + a) / ((k + n + 2*a) * (n - k))
                let p = self.o_add(&one, &self.o_pow(&self.int(-1), &nk));
                let num = self.o_mul(&self.o_mul(&two, &p), &self.o_add(&k, a));
                let kn2a = self.o_add(&self.o_add(&k, n), &a2);
                let factor1 = self.o_div(&num, &self.o_mul(&kn2a, &nk));
                // 2*(k + 1) / ((k + 2*a) * (2*k + 2*a + 1)) + 2 / (k + n + 2*a)
                let t1 = self.o_div(
                    &self.o_mul(&two, &self.o_add(&k, &one)),
                    &self.o_mul(
                        &self.o_add(&k, &a2),
                        &self.o_add(&self.o_add(&self.o_mul(&two, &k), &a2), &one),
                    ),
                );
                let factor2 = self.o_add(&t1, &self.o_div(&two, &kn2a));
                let gk = self.o_f(Func::Gegenbauer, &[&k, a, x]);
                let gn = self.o_f(Func::Gegenbauer, &[n, a, x]);
                self.o_add(&self.o_mul(&factor1, &gk), &self.o_mul(&factor2, &gn))
            }
            Func::AssocLaguerre => {
                // assoc_laguerre(k, alpha, x) / (n - alpha)
                let (alpha, x) = (&args[1], &args[2]);
                let l = self.o_f(Func::AssocLaguerre, &[&k, alpha, x]);
                self.o_div(&l, &self.sub_(n, alpha))
            }
            _ => unreachable!("no derivative in a parameter"),
        };
        self.o_sum(&kern, &k, &self.zero(), &n1)
    }
    fn o_check_index(&self, n: &Expr) -> Result<()> {
        let fact = facts(n);
        if fact.negative() == Some(true) || fact.integer() == Some(false) {
            return Err(Error::InvalidArgument(
                "Error: n should be a non-negative integer.".into(),
            ));
        }
        Ok(())
    }
}
