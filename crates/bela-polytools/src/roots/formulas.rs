//! The closed-form root formulas of `polyroots.py` (`roots_linear`,
//! `roots_quadratic`, `roots_cubic`, `_roots_quartic_euler`,
//! `roots_quartic` and `roots_binomial`).
//!
//! Upstream writes their arithmetic with Python operators, so each binary
//! operation dispatches as `a + b` does: left to right, one pair at a time,
//! and through the reflected operators of higher-priority operands (an
//! `AccumBounds` coefficient keeps `Add(expr, bounds)` unevaluated where
//! `Add(expr, bounds)` built in one call would merge the bounds).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{RootsOpts, is_int, unpack_coeffs};
use crate::Result;
use crate::assume::facts;
use crate::build::expand::Hints;
use crate::expr::{Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::poly::Poly;

#[cfg(test)]
#[path = "binomial_tests.rs"]
mod binomial_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsFormulasContext {
    /// `roots_linear(f)`.
    fn roots_linear(&self, f: &Poly) -> Result<Vec<Expr>>;
    /// `roots_quadratic(f)`.
    fn roots_quadratic(&self, f: &Poly) -> Result<Vec<Expr>>;
}

impl RootsFormulasContext for crate::Context {
    fn roots_linear(&self, f: &Poly) -> Result<Vec<Expr>> {
        let r = self.py_div(&self.py_neg(&self.nth0(f, 0))?, &self.nth0(f, 1))?;
        let r = if !f.dom.is_numerical() {
            self.simplify_for(&f.dom, &r)?
        } else {
            r
        };
        Ok(vec![r])
    }
    fn roots_quadratic(&self, f: &Poly) -> Result<Vec<Expr>> {
        self.roots_quadratic_with_domain(f, &f.dom)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsFormulasContextInternal {
    /// `a ** n` for a Python int `n`.
    fn o_pow_i(&self, a: &Expr, n: i64) -> Result<Expr>;
    /// `n * a` for a Python int `n`.
    fn o_imul(&self, n: i64, a: &Expr) -> Result<Expr>;
    /// `a / n` for a Python int `n`.
    fn o_idiv(&self, a: &Expr, n: i64) -> Result<Expr>;
    /// `roots_quadratic`'s `_sqrt`: even powers come out of the root.
    fn sqrt_squares(&self, d: &Expr) -> Result<Expr>;
    /// Read actual coefficients while retaining the formal domain's expression
    /// normalization policy. This is not arithmetic over a nonfinite field.
    fn roots_quadratic_with_domain(
        &self,
        f: &Poly,
        domain: &bela_polys::domain::Dom,
    ) -> Result<Vec<Expr>>;
    /// Python's `x1 * x2 * ...`: left to right, one pair at a time.
    fn o_prod(&self, v: &[Expr]) -> Result<Expr>;
    /// `roots_cubic(f, trig)`.
    fn roots_cubic(&self, f: &Poly, trig: bool) -> Result<Vec<Expr>>;
    /// Cubic formula after monic normalization in the original domain.
    fn roots_cubic_monic_coefficients(&self, cs: &[Expr]) -> Result<Vec<Expr>>;
    /// `_roots_quartic_euler(p, q, r, a)`.
    fn roots_quartic_euler(
        &self,
        p: &Expr,
        q: &Expr,
        r: &Expr,
        a: &Expr,
    ) -> Result<Option<Vec<Expr>>>;
    /// `roots_quartic(f)`.
    fn roots_quartic(&self, f: &Poly) -> Result<Vec<Expr>>;
    /// A factored nth root, up to an nth root of unity, and its coefficient sign.
    /// For finite nonzero z, Log(root(z,n)) = Log(z)/n. Consequently
    /// (root(z,n)**m)**n = z**m, even for noninteger/complex m. Decompose
    /// each product factor ONCE: unwrapping z again loses branches (e.g.
    /// z=x**2, m=1/2). Integer perfect powers still lose their radicals.
    fn binomial_alpha(&self, base: &Expr, n: i64) -> Result<(Expr, bool)>;
    /// `roots_binomial(f)`.
    fn roots_binomial(&self, f: &Poly) -> Result<Vec<Expr>>;
}

impl RootsFormulasContextInternal for crate::Context {
    fn o_pow_i(&self, a: &Expr, n: i64) -> Result<Expr> {
        self.py_pow(a, &self.int(n))
    }
    fn o_imul(&self, n: i64, a: &Expr) -> Result<Expr> {
        self.py_mul(&self.int(n), a)
    }
    fn o_idiv(&self, a: &Expr, n: i64) -> Result<Expr> {
        self.py_div(a, &self.int(n))
    }
    fn sqrt_squares(&self, d: &Expr) -> Result<Expr> {
        let mut co = vec![];
        let mut other = vec![];
        for di in self.make_mul_args(d) {
            if let Node::Pow([b, x]) = di.node()
                && let Some(n) = is_int(x)
                && n.is_even()
            {
                let half = n.to_big() / 2;
                co.push(self.pow_(b, &self.number(Number::Integer(Integer::from_big(half)))));
                continue;
            }
            other.push(di);
        }
        if !co.is_empty() {
            let d = self.mul_(other);
            return self.py_mul(&self.mul_(co), &self.sq(&d));
        }
        Ok(self.sq(d))
    }
    fn roots_quadratic_with_domain(
        &self,
        f: &Poly,
        domain: &bela_polys::domain::Dom,
    ) -> Result<Vec<Expr>> {
        let cs = self.coeffs(f)?;
        let [a, b, c] = unpack_coeffs(&cs)?;
        let numerical = domain.is_numerical();
        let (r0, r1);
        if c.is_zero() {
            let mut x0 = self.zero();
            let mut x1 = self.py_div(&self.py_neg(b)?, a)?;
            if !numerical {
                x1 = self.simplify_for(domain, &x1)?;
            } else if facts(&x1).negative() == Some(true) {
                std::mem::swap(&mut x0, &mut x1);
            }
            (r0, r1) = (x0, x1);
        } else if b.is_zero() {
            let mut r = self.py_div(&self.py_neg(c)?, a)?;
            if !numerical {
                r = self.simplify_for(domain, &r)?;
            }
            let big_r = self.sqrt_squares(&r)?;
            (r0, r1) = (self.py_neg(&big_r)?, big_r);
        } else {
            let mut d = self.py_sub(&self.o_pow_i(b, 2)?, &self.py_mul(&self.o_imul(4, a)?, c)?)?;
            let aa = self.o_imul(2, a)?;
            let mut bb = self.py_div(&self.py_neg(b)?, &aa)?;
            if !numerical {
                d = self.simplify_for(domain, &d)?;
                bb = self.simplify_for(domain, &bb)?;
            }
            let dd = self.factor_terms(
                &self.py_div(&self.sqrt_squares(&d)?, &aa)?,
                false,
                false,
                true,
            );
            let mut x0 = self.py_sub(&bb, &dd)?;
            let mut x1 = self.py_add(&bb, &dd)?;
            if facts(a).negative() == Some(true) {
                std::mem::swap(&mut x0, &mut x1);
            } else if !numerical {
                x0 = self.expand_2arg(&x0);
                x1 = self.expand_2arg(&x1);
            }
            (r0, r1) = (x0, x1);
        }
        Ok(vec![r0, r1])
    }
    fn o_prod(&self, v: &[Expr]) -> Result<Expr> {
        let (first, rest) = v.split_first().expect("a factor");
        rest.iter()
            .try_fold(first.clone(), |acc, x| self.py_mul(&acc, x))
    }
    fn roots_cubic(&self, f: &Poly, trig: bool) -> Result<Vec<Expr>> {
        if trig {
            let cs = self.coeffs(f)?;
            let [a, b, c, d] = unpack_coeffs(&cs)?;
            let m = |v: Vec<Expr>| self.o_prod(&v);
            let i = |n: i64| self.int(n);
            let p = self.py_div(
                &self.py_sub(&m(vec![i(3), a.clone(), c.clone()])?, &self.o_pow_i(b, 2)?)?,
                &m(vec![i(3), self.o_pow_i(a, 2)?])?,
            )?;
            let q = self.py_div(
                &self.py_add(
                    &self.py_sub(
                        &m(vec![i(2), self.o_pow_i(b, 3)?])?,
                        &m(vec![i(9), a.clone(), b.clone(), c.clone()])?,
                    )?,
                    &m(vec![i(27), self.o_pow_i(a, 2)?, d.clone()])?,
                )?,
                &m(vec![i(27), self.o_pow_i(a, 3)?])?,
            )?;
            let mut disc = self.py_sub(
                &m(vec![i(18), a.clone(), b.clone(), c.clone(), d.clone()])?,
                &m(vec![i(4), self.o_pow_i(b, 3)?, d.clone()])?,
            )?;
            disc = self.py_add(&disc, &m(vec![self.o_pow_i(b, 2)?, self.o_pow_i(c, 2)?])?)?;
            disc = self.py_sub(&disc, &m(vec![i(4), a.clone(), self.o_pow_i(c, 3)?])?)?;
            disc = self.py_sub(
                &disc,
                &m(vec![i(27), self.o_pow_i(a, 2)?, self.o_pow_i(d, 2)?])?,
            )?;
            if facts(&disc).extended_positive() == Some(true) {
                let pi = self.special(Special::Pi);
                let mut rv = vec![];
                for k in 0..3 {
                    let s = self.sq(&self.o_idiv(&self.py_neg(&p)?, 3)?);
                    let inner = m(vec![
                        self.py_div(&q, &p)?,
                        self.sq(&self.py_div(&i(-3), &p)?),
                        self.r_rat(3, 2),
                    ])?;
                    let ang = self.py_sub(
                        &self.o_idiv(&self.func_(Func::Acos, vec![inner]), 3)?,
                        &m(vec![i(k), pi.clone(), self.r_rat(2, 3)])?,
                    )?;
                    rv.push(m(vec![i(2), s, self.func_(Func::Cos, vec![ang])])?);
                }
                let shift = self.py_div(&self.o_idiv(b, 3)?, a)?;
                return rv.iter().map(|r| self.py_sub(r, &shift)).collect();
            }
        }
        let cs = self.coeffs(&self.poly_monic(f)?)?;
        self.roots_cubic_monic_coefficients(&cs)
    }
    fn roots_cubic_monic_coefficients(&self, cs: &[Expr]) -> Result<Vec<Expr>> {
        let [_, a, b, c] = unpack_coeffs(cs)?;
        let (a, b, c) = (a.clone(), b.clone(), c.clone());
        if c.is_zero() {
            let xs = self.roots_list(&[self.one(), a, b], RootsOpts::default())?;
            return Ok(vec![xs[0].clone(), self.zero(), xs[1].clone()]);
        }
        let p = self.py_sub(&b, &self.o_idiv(&self.o_pow_i(&a, 2)?, 3)?)?;
        let q = self.py_add(
            &self.py_sub(&c, &self.o_idiv(&self.py_mul(&a, &b)?, 3)?)?,
            &self.o_idiv(&self.o_imul(2, &self.o_pow_i(&a, 3)?)?, 27)?,
        )?;
        // A zero in another form would lead to a division by zero below.
        let settled = |e: Expr| {
            if !e.is_zero() && self.vanishes(&e) == Ok(Some(true)) {
                self.zero()
            } else {
                e
            }
        };
        let (p, q) = (settled(p), settled(q));
        let pon3 = self.o_idiv(&p, 3)?;
        let aon3 = self.o_idiv(&a, 3)?;
        let mut u1 = None;
        if p.is_zero() {
            if q.is_zero() {
                return Ok(vec![self.py_neg(&aon3)?; 3]);
            }
            u1 = Some(if facts(&q).positive() == Some(true) {
                self.py_neg(&self.r_root(&q, 3))?
            } else {
                self.r_root(&self.py_neg(&q)?, 3)
            });
        } else if q.is_zero() {
            let ys =
                self.roots_list(&[self.one(), self.zero(), p.clone()], RootsOpts::default())?;
            return [ys[0].clone(), self.zero(), ys[1].clone()]
                .iter()
                .map(|t| self.py_sub(t, &aon3))
                .collect();
        } else if facts(&q).real() == Some(true) && facts(&q).negative() == Some(true) {
            let inner = self.py_add(
                &self.o_idiv(&self.py_neg(&q)?, 2)?,
                &self.sq(&self.py_add(
                    &self.o_idiv(&self.o_pow_i(&q, 2)?, 4)?,
                    &self.o_pow_i(&pon3, 3)?,
                )?),
            )?;
            u1 = Some(self.py_neg(&self.r_root(&inner, 3))?);
        }
        let coeff = self.o_idiv(
            &self.py_mul(&self.imaginary_unit(), &self.sq(&self.int(3)))?,
            2,
        )?;
        let half = self.r_rat(-1, 2);
        let Some(u1) = u1 else {
            let u1 = self.one();
            let u2 = self.py_add(&half, &coeff)?;
            let u3 = self.py_sub(&half, &coeff)?;
            let (b, c, d) = (a, b, c);
            let d0 = self.py_sub(&self.o_pow_i(&b, 2)?, &self.o_imul(3, &c)?)?;
            let d1 = self.py_add(
                &self.py_sub(
                    &self.o_imul(2, &self.o_pow_i(&b, 3)?)?,
                    &self.py_mul(&self.o_imul(9, &b)?, &c)?,
                )?,
                &self.o_imul(27, &d)?,
            )?;
            let disc = self.py_sub(
                &self.o_pow_i(&d1, 2)?,
                &self.o_imul(4, &self.o_pow_i(&d0, 3)?)?,
            )?;
            let cc = self.r_root(&self.o_idiv(&self.py_add(&d1, &self.sq(&disc))?, 2)?, 3);
            return [u1, u2, u3]
                .iter()
                .map(|uk| {
                    let s = self.py_add(
                        &self.py_add(&b, &self.py_mul(uk, &cc)?)?,
                        &self.py_div(&self.py_div(&d0, &cc)?, uk)?,
                    )?;
                    self.o_idiv(&self.py_neg(&s)?, 3)
                })
                .collect();
        };
        let u2 = self.py_mul(&u1, &self.py_add(&half, &coeff)?)?;
        let u3 = self.py_mul(&u1, &self.py_sub(&half, &coeff)?)?;
        if p.is_zero() {
            return [u1, u2, u3].iter().map(|u| self.py_sub(u, &aon3)).collect();
        }
        [u1, u2, u3]
            .iter()
            .map(|u| {
                self.py_sub(
                    &self.py_add(&self.py_neg(u)?, &self.py_div(&pon3, u)?)?,
                    &aon3,
                )
            })
            .collect()
    }
    fn roots_quartic_euler(
        &self,
        p: &Expr,
        q: &Expr,
        r: &Expr,
        a: &Expr,
    ) -> Result<Option<Vec<Expr>>> {
        let x = self.dummy(Some("x"), &[], None)?;
        // 64*x**3 + 32*p*x**2 + (4*p**2 - 16*r)*x - q**2
        let t1 = self.o_imul(64, &self.o_pow_i(&x, 3)?)?;
        let t2 = self.py_mul(&self.o_imul(32, p)?, &self.o_pow_i(&x, 2)?)?;
        let t3 = self.py_mul(
            &self.py_sub(&self.o_imul(4, &self.o_pow_i(p, 2)?)?, &self.o_imul(16, r)?)?,
            &x,
        )?;
        let eq = self.py_sub(
            &self.py_add(&self.py_add(&t1, &t2)?, &t3)?,
            &self.o_pow_i(q, 2)?,
        )?;
        let f = self.poly_x(&eq, &x, false)?;
        let opts = RootsOpts {
            cubics: false,
            ..RootsOpts::default()
        };
        let raw = self.roots_raw(&f, opts)?;
        let xsols: Vec<Expr> = self
            .roots_merge(raw)
            .into_iter()
            .map(|(k, _)| k)
            .filter(|s| facts(s).rational() == Some(true) && facts(s).nonzero() == Some(true))
            .collect();
        if xsols.is_empty() {
            return Ok(None);
        }
        let key = |e: &Expr| -> num_rational::BigRational {
            match e.as_number() {
                Some(n) => n.to_big_rational().expect("rational"),
                None => unreachable!("rational roots are numbers"),
            }
        };
        let rr = xsols.iter().max_by_key(|e| key(e)).unwrap().clone();
        let c1 = self.sq(&rr);
        let b = self.py_div(&self.py_mul(&self.py_neg(q)?, &c1)?, &self.o_imul(4, &rr)?)?;
        let aa = self.py_sub(&self.py_neg(&rr)?, &self.o_idiv(p, 2)?)?;
        let c2 = self.sq(&self.py_add(&aa, &b)?);
        let c3 = self.sq(&self.py_sub(&aa, &b)?);
        let nc1 = self.py_neg(&c1)?;
        Ok(Some(vec![
            self.py_sub(&self.py_sub(&c1, &c2)?, a)?,
            self.py_sub(&self.py_sub(&nc1, &c3)?, a)?,
            self.py_sub(&self.py_add(&nc1, &c3)?, a)?,
            self.py_sub(&self.py_add(&c1, &c2)?, a)?,
        ]))
    }
    fn roots_quartic(&self, f: &Poly) -> Result<Vec<Expr>> {
        let cs = self.coeffs(&self.poly_monic(f)?)?;
        let [_, a, b, c, d] = unpack_coeffs(&cs)?;
        if d.is_zero() {
            let mut out = vec![self.zero()];
            out.extend(self.roots_list(
                &[self.one(), a.clone(), b.clone(), c.clone()],
                RootsOpts::default(),
            )?);
            return Ok(out);
        }
        if self.o_pow_i(&self.py_div(c, a)?, 2)? == *d {
            let x = f.gens[0].clone();
            let m = self.py_div(c, a)?;
            // x**2 + a*x + b - 2*m
            let gx = self.py_sub(
                &self.py_add(
                    &self.py_add(&self.o_pow_i(&x, 2)?, &self.py_mul(a, &x)?)?,
                    b,
                )?,
                &self.o_imul(2, &m)?,
            )?;
            let g = self.poly_x(&gx, &x, false)?;
            let zs = self.roots_quadratic(&g)?;
            let h = |z: &Expr| -> Result<Poly> {
                let hx = self.py_add(
                    &self.py_sub(&self.o_pow_i(&x, 2)?, &self.py_mul(z, &x)?)?,
                    &m,
                )?;
                self.poly_x(&hx, &x, false)
            };
            let mut out = self.roots_quadratic(&h(&zs[0])?)?;
            out.extend(self.roots_quadratic(&h(&zs[1])?)?);
            return Ok(out);
        }
        let a2 = self.o_pow_i(a, 2)?;
        let e = self.py_sub(b, &self.o_idiv(&self.o_imul(3, &a2)?, 8)?)?;
        let ff = self.mexpand(&self.py_add(
            c,
            &self.py_mul(a, &self.py_sub(&self.o_idiv(&a2, 8)?, &self.o_idiv(b, 2)?)?)?,
        )?);
        let aon4 = self.o_idiv(a, 4)?;
        let inner = self.py_add(
            &self.py_mul(
                a,
                &self.py_sub(
                    &self.o_idiv(&self.o_imul(3, &a2)?, 64)?,
                    &self.o_idiv(b, 4)?,
                )?,
            )?,
            c,
        )?;
        let g = self.mexpand(&self.py_sub(d, &self.py_mul(&aon4, &inner)?)?);
        if facts(&ff).zero() == Some(true) {
            let ys: Vec<Expr> = self
                .roots_list(&[self.one(), e.clone(), g.clone()], RootsOpts::default())?
                .iter()
                .map(|t| self.sq(t))
                .collect();
            let (y1, y2) = (&ys[0], &ys[1]);
            return [self.py_neg(y1)?, self.py_neg(y2)?, y1.clone(), y2.clone()]
                .iter()
                .map(|t| self.py_sub(t, &aon4))
                .collect();
        }
        if facts(&g).zero() == Some(true) {
            let mut y = vec![self.zero()];
            y.extend(self.roots_list(
                &[self.one(), self.zero(), e.clone(), ff.clone()],
                RootsOpts::default(),
            )?);
            return y.iter().map(|t| self.py_sub(t, &aon4)).collect();
        }
        if let Some(sols) = self.roots_quartic_euler(&e, &ff, &g, &aon4)? {
            return Ok(sols);
        }
        // Ferrari's method.
        // p = -e**2/12 - g
        let p = self.py_sub(&self.o_idiv(&self.py_neg(&self.o_pow_i(&e, 2)?)?, 12)?, &g)?;
        // q = -e**3/108 + e*g/3 - f**2/8
        let q = self.py_sub(
            &self.py_add(
                &self.o_idiv(&self.py_neg(&self.o_pow_i(&e, 3)?)?, 108)?,
                &self.o_idiv(&self.py_mul(&e, &g)?, 3)?,
            )?,
            &self.o_idiv(&self.o_pow_i(&ff, 2)?, 8)?,
        )?;
        let th = self.r_rat(1, 3);
        let ans = |y: &Expr| -> Result<Vec<Expr>> {
            let w = self.sq(&self.py_add(&e, &self.o_imul(2, y)?)?);
            let arg1 = self.py_add(&self.o_imul(3, &e)?, &self.o_imul(2, y)?)?;
            let arg2 = self.py_div(&self.o_imul(2, &ff)?, &w)?;
            let mut out = vec![];
            for s in [-1, 1] {
                let root = self.sq(&self.py_neg(&self.py_add(&arg1, &self.o_imul(s, &arg2)?)?)?);
                for t in [-1, 1] {
                    let v = self.py_sub(&self.o_imul(s, &w)?, &self.o_imul(t, &root)?)?;
                    out.push(self.py_sub(&self.o_idiv(&v, 2)?, &aon4)?);
                }
            }
            Ok(out)
        };
        let p = self.mexpand(&p);
        let e56 = self.py_mul(&e, &self.r_rat(-5, 6))?;
        let y1 = self.py_sub(&e56, &self.py_pow(&q, &th)?)?;
        if facts(&p).zero() == Some(true) {
            return ans(&y1);
        }
        let root = self.sq(&self.py_add(
            &self.o_idiv(&self.o_pow_i(&q, 2)?, 4)?,
            &self.o_idiv(&self.o_pow_i(&p, 3)?, 27)?,
        )?);
        let r = self.py_add(&self.o_idiv(&self.py_neg(&q)?, 2)?, &root)?;
        let u = self.py_pow(&r, &th)?;
        let y2 = self.py_sub(
            &self.py_add(&e56, &u)?,
            &self.o_idiv(&self.py_div(&p, &u)?, 3)?,
        )?;
        if facts(&p).zero() == Some(false) {
            return ans(&y2);
        }
        // Sort it out once the coefficients' values are known.
        let eq = self.relational(crate::expr::Compound::Equality, &p, &self.zero())?;
        Ok(ans(&y1)?
            .into_iter()
            .zip(ans(&y2)?)
            .map(|(a1, a2)| self.piecewise(vec![(a1, eq.clone()), (a2, self.boolean(true))], true))
            .collect())
    }
    fn binomial_alpha(&self, base: &Expr, n: i64) -> Result<(Expr, bool)> {
        let factored = self.factor(base, &[])?;
        let (coefficient, rest) = self.as_coeff_mul(&factored);
        let coefficient = coefficient.expr(self);
        let minus = facts(&coefficient).negative() == Some(true);
        let magnitude = if minus {
            self.py_neg(&coefficient)?
        } else {
            coefficient
        };
        let mut terms = vec![self.r_root(&magnitude, n)];
        for factor in self.make_mul_args(&rest) {
            let (fac, multiplicity) = self.as_base_exp(&factor);
            terms.push(self.py_pow(&self.r_root(&fac, n), &multiplicity)?);
        }
        Ok((self.mul_(terms), minus))
    }
    fn roots_binomial(&self, f: &Poly) -> Result<Vec<Expr>> {
        let n = self.deg(f);
        // Preserve 1.14's malformed-input contract without a zero-denominator
        // panic. Public roots() handles constant polynomials before this helper.
        if n < 0 {
            return Err(crate::Error::Type("Cannot convert -oo to int".into()));
        }
        if n == 0 {
            return Ok(vec![self.nan(), self.nan()]);
        }
        let (a, b) = (self.nth0(f, n as usize), self.nth0(f, 0));
        let base = self.py_neg(&self.cancel(&self.py_div(&b, &a)?, &[])?)?;
        // The scalar principal-Log proof does not cover interval-valued or
        // nonfinite expressions. Preserve their complete 1.14 construction and
        // ordering, rather than silently adopting master's unrelated policies.
        let legacy = crate::traverse::any_post_order(std::slice::from_ref(&base), |e| {
            crate::calculus::accumbounds::is_accum(e)
                || matches!(
                    e.node(),
                    Node::Special(
                        Special::NaN
                            | Special::Infinity
                            | Special::NegativeInfinity
                            | Special::ComplexInfinity
                    )
                )
        });
        let (mut alpha, minus) = if legacy {
            (self.r_root(&base, n), false)
        } else {
            self.binomial_alpha(&base, n)?
        };
        if crate::assume::is_number(&alpha) {
            alpha = self.expand_complex_(&alpha);
        }
        let even = n % 2 == 0;
        // Indices are in units of pi/n: even ones solve zeta**n=1,
        // odd ones solve zeta**n=-1. Real roots first, then conjugate
        // pairs by increasing real part, negative imaginary member first.
        let mut ks: Vec<i64> = vec![];
        if legacy {
            let negative = facts(&base).negative() == Some(true);
            let mut imax = n / 2;
            if even {
                ks.push(n);
                imax -= 1;
            }
            if !negative {
                ks.push(0);
            }
            for k in (1..=imax).rev() {
                if negative {
                    ks.extend([2 * k, -2 * k]);
                } else {
                    ks.extend([-2 * k, 2 * k]);
                }
            }
            if negative {
                ks.push(0);
            }
        } else if !minus {
            if even {
                ks.push(n);
            }
            ks.push(0);
            for k in (1..=(n - 1) / 2).rev() {
                ks.extend([-2 * k, 2 * k]);
            }
        } else {
            if !even {
                ks.push(n);
            }
            for k in (0..n / 2).rev() {
                ks.extend([-(2 * k + 1), 2 * k + 1]);
            }
        }
        // I*pi/n
        let d = self.o_idiv(
            &self.py_mul(&self.imaginary_unit(), &self.special(Special::Pi))?,
            n,
        )?;
        let no_power_base = Hints {
            power_base: false,
            ..Hints::default()
        };
        let mut roots = vec![];
        for k in ks {
            let zeta = self.expand_complex_(&self.func_(Func::Exp, vec![self.o_imul(k, &d)?]));
            roots.push(self.expand_with(&self.py_mul(&alpha, &zeta)?, &no_power_base));
        }
        Ok(roots)
    }
}
