//! Rational functions that are their own conjugates, written with real
//! functions: a Laurent polynomial in phases with real values is a sum of
//! cosines and sines, and one in growths may be one of hyperbolic functions.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polys::domain::Dom;
use bela_polytools::options::PolyOpts;
use bela_polytools::poly::{Mult, Poly};
use bela_polytools::prelude::PolytoolsFactorContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use num_rational::BigRational;
use num_traits::Zero as _;

use super::polynomial::{Gaussian, Laurent, Symmetric, content};
use super::rewrite::gaussian;
use super::{Kind, Variable};
use crate::expr::{Context, Expr, Func, Special};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::prde::rational;
use crate::risch::poly as P;

/// The variables that the exponents of a [`Laurent`] refer to.
pub(super) struct Field<'a> {
    pub(super) c: &'a Context,
    pub(super) variables: Vec<Variable>,
}

/// `unit` times the irreducible factors with their exponents.
pub(super) struct Factored {
    pub(super) unit: Gaussian,
    pub(super) factors: Vec<(Laurent, i64)>,
}

/// Factors collected for a product of real functions.
struct Product {
    unit: Gaussian,
    /// Twice the exponents of a monomial.
    shift: Vec<i64>,
    parts: Vec<Expr>,
}

impl Field<'_> {
    pub(super) fn zero_shift(&self) -> Vec<i64> {
        vec![0; self.variables.len()]
    }

    /// `e` with `I` for `-I` and the reciprocal of every phase.
    pub(super) fn conjugate(&self, e: &Expr) -> Expr {
        let c = self.c;
        let i = c.special(Special::ImaginaryUnit);
        let mut map: ExprMap<Expr> = ExprMap::default();
        map.insert(i.clone(), c.neg_(&i));
        for v in &self.variables {
            if v.kind == Kind::Phase {
                map.insert(v.symbol.clone(), c.pow_(&v.symbol, &c.int(-1)));
            }
        }
        c.xreplace_one(e, &map)
    }

    fn laurent(&self, p: &Poly) -> Option<Laurent> {
        let position = |g: &Expr| self.variables.iter().position(|v| v.symbol == *g);
        let at: Vec<usize> = p.gens.iter().map(position).collect::<Option<_>>()?;
        let mut terms = vec![];
        for (exponents, k) in P::terms(self.c, p) {
            let mut all = self.zero_shift();
            for (i, n) in at.iter().zip(exponents) {
                all[*i] = i64::try_from(n).ok()?;
            }
            terms.push((all, gaussian(self.c, &k)?));
        }
        Some(Laurent::from_terms(terms))
    }

    /// `(e + conjugate(e))/2` for a rational function of the variables.
    pub(super) fn real_part(&self, e: &Expr) -> Option<Expr> {
        let c = self.c;
        let half = c.rat(1.into(), 2.into());
        let e = c.cancel(e, &[]).ok()?;
        if e.is_zero() {
            return Some(e);
        }
        let used = self.variables.iter().filter(|v| crate::has(&e, &v.symbol));
        let gens: Vec<Expr> = used.map(|v| v.symbol.clone()).collect();
        let (n, d) = c.as_numer_denom(&e);
        let polynomial = |p: &Expr| self.laurent(&P::poly(c, p, &gens).ok()?);
        if !gens.is_empty()
            && let (Some(n), Some(d)) = (polynomial(&n), polynomial(&d))
            && let Some((k, shift)) = d.conjugate(&self.variables).ratio(&d)
        {
            // The conjugate has the same denominator: no common divisor to find.
            let back: Vec<i64> = shift.iter().map(|n| -n).collect();
            let other = n.conjugate(&self.variables);
            let sum = n.plus(&other.times_term(&back, &k.inverse()));
            return Some(c.mul_(vec![
                half,
                self.symbolic(&sum),
                c.pow_(&self.symbolic(&d), &c.int(-1)),
            ]));
        }
        Some(c.mul_(vec![half, c.add2_(&e, &self.conjugate(&e))]))
    }

    /// The irreducible factors over the Gaussian rational numbers of a rational
    /// function of the variables that isn't 0.
    pub(super) fn factored(&self, e: &Expr) -> Option<Factored> {
        if let Some(unit) = gaussian(self.c, e) {
            let factors = vec![];
            return (!unit.is_zero()).then_some(Factored { unit, factors });
        }
        let used = |v: &&Variable| crate::has(e, &v.symbol);
        let options = PolyOpts {
            gens: (self.variables.iter().filter(used))
                .map(|v| v.symbol.clone())
                .collect(),
            domain: Some(Dom::QQ_I),
            ..Default::default()
        };
        let (unit, over, under) = self.c.factor_list_polys(e, false, &options, true).ok()?;
        let mut factors = vec![];
        for (list, sign) in [(over, 1), (under, -1)] {
            for (p, n) in list {
                let n = match n {
                    Mult::Py(n) => n,
                    Mult::Ex(n) => match n.as_number() {
                        Some(Number::Integer(n)) => n.to_i64()?,
                        _ => return None,
                    },
                };
                factors.push((self.laurent(&p)?, sign * n));
            }
        }
        let unit = gaussian(self.c, &unit)?;
        Some(Factored { unit, factors })
    }

    /// `sum(n*angle)` over the variables of one kind.
    pub(super) fn angle(&self, exponents: &[i64], kind: Kind) -> Expr {
        let c = self.c;
        let terms = exponents.iter().zip(&self.variables);
        c.add_(
            terms
                .filter(|(n, v)| **n != 0 && v.kind == kind)
                .map(|(n, v)| c.mul_(vec![c.int(*n), v.angle.clone()]))
                .collect(),
        )
    }

    /// The powers of symbols and, with `growths`, the exponentials of a term.
    fn monomial(&self, exponents: &[i64], growths: bool) -> Expr {
        let c = self.c;
        let mut factors = vec![];
        for (n, v) in exponents.iter().zip(&self.variables) {
            if *n != 0 && v.kind == Kind::Real {
                factors.push(c.pow_(&v.symbol, &c.int(*n)));
            }
        }
        let angle = self.angle(exponents, Kind::Growth);
        if growths && !angle.is_zero() {
            factors.push(c.func_(Func::Exp, vec![angle]));
        }
        c.mul_(factors)
    }

    /// The sum with coefficients without a common factor, and that factor.
    fn sum(&self, terms: Vec<(BigRational, Expr)>) -> (BigRational, Expr) {
        let c = self.c;
        let numbers: Vec<_> = terms.iter().map(|t| t.0.clone()).collect();
        let common = content(&numbers);
        let terms = terms
            .into_iter()
            .map(|(k, e)| c.mul_(vec![rational(c, &(k / &common)), e]));
        (common.clone(), c.add_(terms.collect()))
    }

    /// Of two exponent vectors with opposite signs the one that is written: the
    /// first multiple of `x` in it is positive.
    fn leads(&self, exponents: &[i64], kind: Kind) -> Option<bool> {
        let of = |with_x: bool| {
            let mut each = exponents.iter().zip(&self.variables);
            each.find(|(n, v)| **n != 0 && v.kind == kind && v.has_x == with_x)
                .map(|(n, _)| *n > 0)
        };
        of(true).or_else(|| of(false))
    }

    /// A polynomial that is its own conjugate, up to the rational factor.
    pub(super) fn real(&self, p: &Laurent) -> (BigRational, Expr) {
        let c = self.c;
        let two = BigRational::from_integer(2.into());
        let mut terms = vec![];
        for (exponents, k) in p.0.iter().rev() {
            let rest = self.monomial(exponents, true);
            let angle = match self.leads(exponents, Kind::Phase) {
                Some(true) => self.angle(exponents, Kind::Phase),
                Some(false) => continue,
                None => {
                    terms.push((k.re.clone(), rest));
                    continue;
                }
            };
            for (f, k) in [(Func::Cos, &two * &k.re), (Func::Sin, -&two * &k.im)] {
                if !k.is_zero() {
                    let value = c.func_(f, vec![angle.clone()]);
                    terms.push((k, c.mul_(vec![rest.clone(), value])));
                }
            }
        }
        self.sum(terms)
    }

    /// A polynomial that is even or odd in the growths, up to the factor.
    pub(super) fn hyperbolic(&self, p: &Laurent, odd: bool) -> (BigRational, Expr) {
        let c = self.c;
        let two = BigRational::from_integer(2.into());
        let mut terms = vec![];
        for (exponents, k) in p.0.iter().rev() {
            let rest = self.monomial(exponents, false);
            match self.leads(exponents, Kind::Growth) {
                Some(true) => {
                    let f = if odd { Func::Sinh } else { Func::Cosh };
                    let value = c.func_(f, vec![self.angle(exponents, Kind::Growth)]);
                    terms.push((&two * &k.re, c.mul_(vec![rest, value])));
                }
                Some(false) => {}
                None => terms.push((k.re.clone(), rest)),
            }
        }
        self.sum(terms)
    }

    /// `p*unit*w**(-shift/2)` for a symmetric `p` with an even shift.
    pub(super) fn centered(&self, p: &Laurent, s: &Symmetric) -> Option<(BigRational, Expr)> {
        if s.shift.iter().any(|n| n % 2 != 0) {
            return None;
        }
        let back: Vec<i64> = s.shift.iter().map(|n| -n / 2).collect();
        let t = p.times_term(&back, &s.unit);
        Some(if p.is_complex(&self.variables) {
            self.real(&t)
        } else {
            self.hyperbolic(&t, s.odd)
        })
    }

    /// `p` in the symbols of the variables.
    pub(super) fn symbolic(&self, p: &Laurent) -> Expr {
        let c = self.c;
        let i = c.special(Special::ImaginaryUnit);
        let term = |(exponents, k): (&Vec<i64>, &Gaussian)| {
            let imaginary = c.mul_(vec![rational(c, &k.im), i.clone()]);
            let mut factors = vec![c.add2_(&rational(c, &k.re), &imaginary)];
            for (n, v) in exponents.iter().zip(&self.variables) {
                if *n != 0 {
                    factors.push(c.pow_(&v.symbol, &c.int(*n)));
                }
            }
            c.mul_(factors)
        };
        c.add_(p.0.iter().map(term).collect())
    }

    /// Multiplies `product` by `p**n` for a symmetric `p`; false if its shift
    /// is odd.
    fn take(&self, product: &mut Product, p: &Laurent, n: i64) -> Option<bool> {
        let s = p.symmetric(&self.variables)?;
        let Some((k, t)) = self.centered(p, &s) else {
            return Some(false);
        };
        let k = Gaussian::real(k).times(&s.unit.inverse());
        product.unit = product.unit.times(&k.power(n));
        for (sum, s) in product.shift.iter_mut().zip(&s.shift) {
            *sum += s * n;
        }
        product.parts.push(self.c.pow_(&t, &self.c.int(n)));
        Some(true)
    }

    /// A rational function that is its own conjugate, in real functions.
    pub(super) fn real_quotient(&self, e: &Expr) -> Option<Expr> {
        let c = self.c;
        let e = c.cancel(e, &[]).ok()?;
        if e.is_zero() {
            return Some(e);
        }
        let Factored { unit, factors } = self.factored(&e)?;
        let mut factors = self.merged(factors);
        let mut product = Product {
            unit,
            shift: self.zero_shift(),
            parts: vec![],
        };
        let mut odd: Vec<(Laurent, i64)> = vec![];
        while let Some((p, n)) = factors.pop() {
            if !p.is_complex(&self.variables) && p.symmetric(&self.variables).is_none() {
                let (k, t) = self.real(&p);
                product.unit = product.unit.times(&Gaussian::real(k).power(n));
                product.parts.push(c.pow_(&t, &c.int(n)));
                continue;
            }
            match self.take(&mut product, &p, n) {
                Some(true) => {}
                // As in sin(u)**2 for (exp(I*u) - 1)**2*(exp(I*u) + 1)**2.
                Some(false) if n % 2 == 0 => factors.push((p.times(&p), n / 2)),
                Some(false) => odd.push((p, n)),
                None => {
                    let conjugate = p.conjugate(&self.variables);
                    let found = factors.iter().enumerate().find_map(|(j, (q, m))| {
                        q.ratio(&conjugate).filter(|_| *m == n).map(|r| (j, r))
                    });
                    let (j, (k, shift)) = found?;
                    factors.remove(j);
                    product.unit = product.unit.times(&k.power(n));
                    for (sum, s) in product.shift.iter_mut().zip(&shift) {
                        *sum += 2 * s * n;
                    }
                    factors.push((p.times(&conjugate), n));
                }
            }
        }
        self.odd_ones(&mut product, odd)?;
        if product.shift.iter().any(|n| n % 2 != 0) || !product.unit.im.is_zero() {
            return None;
        }
        let half: Vec<i64> = product.shift.iter().map(|n| n / 2).collect();
        if !self.angle(&half, Kind::Phase).is_zero() {
            return None;
        }
        product.parts.push(self.monomial(&half, true));
        product.parts.push(rational(c, &product.unit.re));
        Some(c.mul_(product.parts))
    }

    /// `factors` with the product for two that are symmetric or conjugates, have
    /// the same exponent, and have a product with no more terms than one of
    /// them, such as `cos(2*u)` for `cos(u) - sin(u)` and `cos(u) + sin(u)`.
    pub(super) fn merged<T: PartialEq>(&self, factors: Vec<(Laurent, T)>) -> Vec<(Laurent, T)> {
        let mut out: Vec<(Laurent, T)> = vec![];
        for (mut p, n) in factors {
            while let Some((j, product)) = out.iter().enumerate().find_map(|(j, (q, m))| {
                if *m != n || bela_par::work::stop() {
                    return None;
                }
                let product = p.times(q);
                let short = product.0.len() <= p.0.len().max(q.0.len());
                let symmetric = product.symmetric(&self.variables).is_some();
                (short && symmetric).then_some((j, product))
            }) {
                out.remove(j);
                p = product;
            }
            out.push((p, n));
        }
        out
    }

    /// The factors with an odd shift, which only together are functions of
    /// whole angles: those with the same exponent if they can, else all.
    fn odd_ones(&self, product: &mut Product, mut odd: Vec<(Laurent, i64)>) -> Option<()> {
        let mut left = vec![];
        while let Some((p, n)) = odd.pop() {
            let (same, others): (Vec<_>, Vec<_>) = odd.into_iter().partition(|(_, m)| *m == n);
            odd = others;
            let whole = same.iter().fold(p.clone(), |all, (q, _)| all.times(q));
            if !matches!(self.take(product, &whole, n), Some(true)) {
                left.push((p, n));
                left.extend(same);
            }
        }
        if left.is_empty() {
            return Some(());
        }
        // Only the odd parts of the exponents matter.
        let mut whole = Laurent::from_terms([(self.zero_shift(), Gaussian::one())]);
        for (p, n) in left {
            whole = whole.times(&p);
            if n != 1 {
                self.take(product, &p.times(&p), (n - 1) / 2)?;
            }
        }
        match self.take(product, &whole, 1) {
            Some(true) => Some(()),
            _ if whole.is_complex(&self.variables) => None,
            // Growths may stay exponentials.
            _ => {
                let (k, t) = self.real(&whole);
                product.unit = product.unit.times(&Gaussian::real(k));
                product.parts.push(t);
                Some(())
            }
        }
    }

    /// `e` as a sum of powers of `x`, if its denominator is free of it.
    pub(super) fn by_powers(&self, e: &Expr, x: &Expr) -> Option<Vec<(usize, Expr)>> {
        let c = self.c;
        let e = c.cancel(e, &[]).ok()?;
        let (n, d) = c.as_numer_denom(&e);
        if crate::has(&d, x) || !crate::has(&n, x) {
            return Some(vec![(0, e)]);
        }
        let p = P::poly(c, &n, std::slice::from_ref(x)).ok()?;
        let terms = P::terms(c, &p).into_iter();
        Some(terms.map(|(n, k)| (n[0], c.div_(&k, &d))).collect())
    }
}
