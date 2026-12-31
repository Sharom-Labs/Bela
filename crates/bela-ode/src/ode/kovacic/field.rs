//! Rational functions of `x` over the field of the constants of an equation:
//! the rational numbers, with the parameters and algebraic numbers it has.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::Result;
use crate::expr::{Context, Expr};
use crate::ode::util::*;
use bela_polys::densebasic::Dmp;
use bela_polys::domain::{Coef, Dom};
use bela_polytools::options::PolyOpts;
use bela_polytools::poly::{Poly, dom_coef_to_expr, gen_expr, poly_err};

pub(super) struct Field<'a> {
    pub c: &'a Context,
    pub x: Expr,
    pub dom: Dom,
}

/// A rational function in lowest terms with a monic denominator.
#[derive(Clone, Debug)]
pub(super) struct Fraction {
    pub num: Poly,
    pub den: Poly,
}

/// Whether zero is recognized in the domain: an algebraic number must not
/// have become a variable.
fn decidable(dom: &Dom) -> bool {
    match dom {
        Dom::ZZ | Dom::QQ | Dom::ZZ_I | Dom::QQ_I | Dom::Alg(_) => true,
        Dom::Poly(ring) | Dom::Frac(ring) => {
            decidable(&ring.dom) && ring.symbols.iter().all(|g| is_symbol(&gen_expr(g)))
        }
        _ => false,
    }
}

impl<'a> Field<'a> {
    /// The field with all the coefficients of `functions`, and those as its
    /// rational functions; `None` if one is not rational in `x`.
    pub fn of(
        c: &'a Context,
        x: &Expr,
        functions: &[Expr],
    ) -> Result<Option<(Field<'a>, Vec<Fraction>)>> {
        let opts = PolyOpts {
            extension: true,
            ..PolyOpts::with_gens(std::slice::from_ref(x))
        };
        let mut parts: Vec<Poly> = vec![];
        for f in functions {
            if has_infinity(f) {
                return Ok(None);
            }
            let (num, den) = numer_denom(c, &together(c, f)?);
            for part in [num, den] {
                let Ok(p) = c.poly_new_opts(&part, &opts) else {
                    return Ok(None);
                };
                if p.gens.len() != 1 || !decidable(&p.dom) {
                    return Ok(None);
                }
                parts.push(p);
            }
        }
        let mut dom = Dom::QQ;
        for p in &parts {
            dom = dom.unify(&p.dom, None).map_err(poly_err)?;
        }
        let dom = dom.get_field();
        if !decidable(&dom) {
            return Ok(None);
        }
        let field = Field {
            c,
            x: x.clone(),
            dom,
        };
        let mut out = vec![];
        for pair in parts.chunks(2) {
            let num = c.poly_set_domain(&pair[0], &field.dom)?;
            let den = c.poly_set_domain(&pair[1], &field.dom)?;
            if c.poly_is_zero(&den) {
                return Ok(None);
            }
            out.push(field.fraction(num, den)?);
        }
        Ok(Some((field, out)))
    }

    // -- constants --

    pub fn int(&self, n: i64) -> Coef {
        self.dom.from_int(n)
    }

    pub fn ratio(&self, p: i64, q: i64) -> Result<Coef> {
        self.over(&self.int(p), &self.int(q))
    }

    pub fn over(&self, a: &Coef, b: &Coef) -> Result<Coef> {
        self.dom.quo(a, b).map_err(poly_err)
    }

    pub fn constant(&self, a: &Coef) -> Expr {
        dom_coef_to_expr(self.c, a, &self.dom)
    }

    pub fn as_integer(&self, a: &Coef) -> Option<i64> {
        self.constant(a).as_number().and_then(num_to_i64)
    }

    /// A square root in the field.
    pub fn root(&self, a: &Coef) -> Result<Option<Coef>> {
        if a.is_zero() {
            return Ok(Some(a.clone()));
        }
        if self.dom == Dom::QQ {
            return Ok(self.dom.exsqrt(a));
        }
        let square = self.poly(vec![self.int(1), self.int(0), self.dom.neg(a)]);
        for (f, _) in self.c.poly_factor_list(&square)?.1 {
            if self.degree(&f) == 1 {
                let f = self.c.poly_set_domain(&f, &self.dom)?;
                let v = self.coefficients(&f);
                return self.over(&self.dom.neg(&v[1]), &v[0]).map(Some);
            }
        }
        Ok(None)
    }

    // -- polynomials --

    /// The polynomial with these coefficients, the leading one first.
    pub fn poly(&self, mut v: Vec<Coef>) -> Poly {
        let lead = v.iter().take_while(|a| a.is_zero()).count();
        v.drain(..lead);
        self.c
            .poly_with(Dmp::L(v), vec![self.x.clone()], self.dom.clone())
    }

    pub fn monomial(&self, a: Coef, n: usize) -> Poly {
        let mut v = vec![self.dom.zero(); n + 1];
        v[0] = a;
        self.poly(v)
    }

    /// The coefficients, the leading one first; none for zero.
    pub fn coefficients(&self, p: &Poly) -> Vec<Coef> {
        match &p.rep {
            Dmp::L(v) => v.clone(),
            Dmp::N(_) => vec![],
        }
    }

    /// The degree, -1 for zero.
    pub fn degree(&self, p: &Poly) -> i64 {
        self.coefficients(p).len() as i64 - 1
    }

    pub fn scaled(&self, p: &Poly, by: &Coef) -> Poly {
        let v = self.coefficients(p);
        self.poly(v.iter().map(|a| self.dom.mul(a, by)).collect())
    }

    pub fn times(&self, a: &Poly, b: &Poly) -> Result<Poly> {
        self.c.poly_mul2(a, b)
    }

    pub fn plus(&self, a: &Poly, b: &Poly) -> Result<Poly> {
        self.c.poly_add(a, b)
    }

    pub fn slope(&self, p: &Poly) -> Result<Poly> {
        self.c.poly_diff(p, 0, 1)
    }

    pub fn divided(&self, a: &Poly, b: &Poly) -> Result<Poly> {
        self.c.poly_quo(a, b)
    }

    pub fn one(&self) -> Poly {
        self.poly(vec![self.int(1)])
    }

    pub fn expression(&self, p: &Poly) -> Expr {
        self.c.poly_as_expr(p)
    }

    /// The irreducible factors, monic, with their multiplicities.
    pub fn factors(&self, p: &Poly) -> Result<Vec<(Poly, usize)>> {
        self.c
            .poly_factor_list(p)?
            .1
            .into_iter()
            .map(|(f, n)| {
                let f = self.c.poly_set_domain(&f, &self.dom)?;
                Ok((self.c.poly_monic(&f)?, n))
            })
            .collect()
    }

    /// `a/b` modulo the irreducible `f`.
    pub fn quotient_modulo(&self, a: &Poly, b: &Poly, f: &Poly) -> Result<Poly> {
        let b = self.c.poly_rem(b, f)?;
        let inverse = if self.degree(&b) == 0 {
            self.poly(vec![self.over(&self.int(1), &self.coefficients(&b)[0])?])
        } else {
            self.c.poly_invert(&b, f)?
        };
        let a = self.c.poly_rem(a, f)?;
        self.c.poly_rem(&self.times(&a, &inverse)?, f)
    }

    // -- fractions --

    pub fn fraction(&self, num: Poly, den: Poly) -> Result<Fraction> {
        if self.c.poly_is_zero(&num) {
            return Ok(Fraction {
                num,
                den: self.one(),
            });
        }
        let common = self.c.poly_gcd2(&num, &den)?;
        let (num, den) = if self.degree(&common) > 0 {
            (self.divided(&num, &common)?, self.divided(&den, &common)?)
        } else {
            (num, den)
        };
        let lead = self.over(&self.int(1), &self.coefficients(&den)[0])?;
        Ok(Fraction {
            num: self.scaled(&num, &lead),
            den: self.scaled(&den, &lead),
        })
    }

    pub fn whole(&self, p: Poly) -> Fraction {
        Fraction {
            num: p,
            den: self.one(),
        }
    }

    pub fn zero(&self) -> Fraction {
        self.whole(self.poly(vec![]))
    }

    pub fn is_zero(&self, f: &Fraction) -> bool {
        self.c.poly_is_zero(&f.num)
    }

    pub fn sum(&self, a: &Fraction, b: &Fraction) -> Result<Fraction> {
        if self.is_zero(a) {
            return Ok(b.clone());
        }
        if self.is_zero(b) {
            return Ok(a.clone());
        }
        let num = self.plus(&self.times(&a.num, &b.den)?, &self.times(&b.num, &a.den)?)?;
        self.fraction(num, self.times(&a.den, &b.den)?)
    }

    pub fn product(&self, a: &Fraction, b: &Fraction) -> Result<Fraction> {
        self.fraction(self.times(&a.num, &b.num)?, self.times(&a.den, &b.den)?)
    }

    pub fn multiple(&self, a: &Fraction, by: &Coef) -> Fraction {
        Fraction {
            num: self.scaled(&a.num, by),
            den: a.den.clone(),
        }
    }

    pub fn times_int(&self, a: &Fraction, n: i64) -> Fraction {
        self.multiple(a, &self.int(n))
    }

    pub fn derivative(&self, a: &Fraction) -> Result<Fraction> {
        let first = self.times(&self.slope(&a.num)?, &a.den)?;
        let second = self.times(&a.num, &self.slope(&a.den)?)?;
        self.fraction(
            self.c.poly_sub(&first, &second)?,
            self.times(&a.den, &a.den)?,
        )
    }

    /// The value of a fraction that is constant.
    pub fn constant_value(&self, a: &Fraction) -> Option<Coef> {
        if self.is_zero(a) {
            return Some(self.dom.zero());
        }
        (self.degree(&a.num) == 0 && self.degree(&a.den) == 0)
            .then(|| self.coefficients(&a.num)[0].clone())
    }

    pub fn fraction_expression(&self, a: &Fraction) -> Expr {
        div(self.c, &self.expression(&a.num), &self.expression(&a.den))
    }

    /// The order of the pole at infinity of the derivative, Kovacic's order of
    /// `a` there: the degree of the denominator less that of the numerator.
    pub fn order_at_infinity(&self, a: &Fraction) -> i64 {
        if self.is_zero(a) {
            return i64::MAX;
        }
        self.degree(&a.den) - self.degree(&a.num)
    }

    /// `n` coefficients of the power series of `num/den`, both given lowest
    /// degree first and `den` with a constant term.
    pub fn power_series(&self, num: &[Coef], den: &[Coef], n: usize) -> Result<Vec<Coef>> {
        let mut out: Vec<Coef> = vec![];
        for i in 0..n {
            let mut v = num.get(i).cloned().unwrap_or_else(|| self.dom.zero());
            for (j, a) in den.iter().enumerate().skip(1).take(i) {
                v = self.dom.sub(&v, &self.dom.mul(a, &out[i - j]));
            }
            out.push(self.over(&v, &den[0])?);
        }
        Ok(out)
    }

    /// The polynomial `p` in powers of `x - at`, lowest degree first.
    pub fn around(&self, p: &Poly, at: &Coef) -> Vec<Coef> {
        let mut v = self.coefficients(p);
        let n = v.len();
        for end in (1..n).rev() {
            for i in 1..=end {
                let carried = self.dom.mul(&v[i - 1], at);
                v[i] = self.dom.add(&v[i], &carried);
            }
        }
        v.reverse();
        v
    }

    /// The coefficient vectors `v` with `sum(v[k]*columns[k]) = 0`: a basis.
    pub fn relations(&self, columns: &[Poly]) -> Result<Vec<Vec<Coef>>> {
        let n = columns.len();
        // Each column, lowest degree first, with its combination of columns.
        let mut reduced: Vec<(usize, Vec<Coef>, Vec<Coef>)> = vec![];
        let mut found = vec![];
        for (k, column) in columns.iter().enumerate() {
            bela_core::interrupt::check_work()?;
            let mut v = self.coefficients(column);
            let mut combination = vec![self.dom.zero(); n];
            combination[k] = self.int(1);
            // The pivot is the leading coefficient.
            loop {
                let lead = v.iter().take_while(|a| a.is_zero()).count();
                v.drain(..lead);
                let Some(top) = v.first() else { break };
                let Some((_, w, other)) = reduced.iter().find(|(size, ..)| *size == v.len()) else {
                    break;
                };
                let factor = self.over(top, &w[0])?;
                for (a, b) in v.iter_mut().zip(w) {
                    *a = self.dom.sub(a, &self.dom.mul(&factor, b));
                }
                for (a, b) in combination.iter_mut().zip(other) {
                    if !b.is_zero() {
                        *a = self.dom.sub(a, &self.dom.mul(&factor, b));
                    }
                }
            }
            if v.is_empty() {
                found.push(combination);
            } else {
                reduced.push((v.len(), v, combination));
            }
        }
        Ok(found)
    }

    /// The polynomials of degree `d` at most in the kernel of the linear map
    /// with the given images of `1, x, x**2, ...`: a basis.
    pub fn kernel(&self, d: usize, image: impl Fn(&Poly) -> Result<Poly>) -> Result<Vec<Poly>> {
        let columns = (0..=d)
            .map(|k| image(&self.monomial(self.int(1), k)))
            .collect::<Result<Vec<_>>>()?;
        Ok(self
            .relations(&columns)?
            .into_iter()
            .map(|mut v| {
                v.reverse();
                self.poly(v)
            })
            .collect())
    }

    /// The polynomial solutions of `sum(a[i]*P^(i)) = 0` of degree `d` at most.
    pub fn polynomial_solutions(&self, a: &[Fraction], d: usize) -> Result<Vec<Poly>> {
        let mut common = self.one();
        for f in a {
            common = self.c.poly_lcm2(&common, &f.den)?;
        }
        let a = a
            .iter()
            .map(|f| self.times(&f.num, &self.divided(&common, &f.den)?))
            .collect::<Result<Vec<_>>>()?;
        self.kernel(d, |p| {
            let mut p = p.clone();
            let mut out = self.poly(vec![]);
            for f in &a {
                out = self.plus(&out, &self.times(f, &p)?)?;
                p = self.slope(&p)?;
            }
            Ok(out)
        })
    }
}
