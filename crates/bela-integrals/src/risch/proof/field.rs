//! Exact arithmetic for the proofs: rational functions over `Q(I)` in the
//! parameters and the monomials of a tower, and polynomials in one of these
//! over the fractions in the others. Zero is recognized for certain. What
//! can't be computed is an error, which ends a proof without one.
use std::sync::Arc;

use bela_par::work;
use bela_polys::domain::{Coef, Dom};
use bela_polys::factorization::dmp_factor_list;
use bela_polys::fields::SFrac;
use bela_polys::rings::{Gen, PolyRing, SPoly};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive as _, Zero as _};

/// Why there is no proof.
pub(super) type Refusal = &'static str;
pub(super) type R<T> = Result<T, Refusal>;

const FAILED: Refusal = "the arithmetic failed";
pub(super) const WORK: Refusal = "it takes too much work";

/// The ring without generators.
pub(super) fn no_variables() -> Arc<PolyRing> {
    PolyRing::new(vec![], Dom::QQ_I)
}

/// `ring` with one more generator, the last one.
pub(super) fn with_variable(ring: &Arc<PolyRing>, name: &str) -> Arc<PolyRing> {
    let mut symbols = ring.symbols.clone();
    symbols.push(Gen::fresh(name));
    PolyRing::new(symbols, Dom::QQ_I)
}

fn spend(a: &SPoly, b: &SPoly) -> R<()> {
    if a.ring.ngens() != b.ring.ngens() {
        return Err("two elements are in different rings");
    }
    work::charge(1 + a.terms.len() * b.terms.len());
    if work::stop() { Err(WORK) } else { Ok(()) }
}

/// A greatest common divisor is found in one step that can't be stopped, and
/// its time grows fast with the degrees. So it is paid for in advance.
fn spend_gcd(a: &SPoly, b: &SPoly) -> R<()> {
    if a.is_ground() || b.is_ground() {
        return Ok(());
    }
    let degrees: usize = (0..a.ring.ngens())
        .map(|v| a.degree_in(v).unwrap_or(0).min(b.degree_in(v).unwrap_or(0)))
        .sum();
    work::charge(a.terms.len() * b.terms.len() * (1 + degrees * degrees));
    if work::stop() { Err(WORK) } else { Ok(()) }
}

/// `p` in `ring`, which has the generators of its own ring and more.
pub(super) fn lifted(p: &SPoly, ring: &Arc<PolyRing>) -> R<SPoly> {
    if Arc::ptr_eq(&p.ring, ring) {
        return Ok(p.clone());
    }
    p.set_ring(ring).map_err(|_| FAILED)
}

/// A rational function in lowest terms.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct El(pub(super) SFrac);

impl El {
    pub(super) fn zero(ring: &Arc<PolyRing>) -> El {
        El(SFrac::zero(ring))
    }

    pub(super) fn one(ring: &Arc<PolyRing>) -> El {
        El(SFrac::one(ring))
    }

    pub(super) fn number(ring: &Arc<PolyRing>, re: BigRational, im: BigRational) -> R<El> {
        El::quotient(
            SPoly::ground(ring, Coef::GRat(Box::new((re, im)))),
            SPoly::one(ring),
        )
    }

    pub(super) fn int(ring: &Arc<PolyRing>, n: i64) -> R<El> {
        El::number(
            ring,
            BigRational::from_integer(n.into()),
            BigRational::zero(),
        )
    }

    pub(super) fn var(ring: &Arc<PolyRing>, i: usize) -> El {
        El(SFrac::raw(SPoly::generator(ring, i), SPoly::one(ring)))
    }

    pub(super) fn poly(p: SPoly) -> R<El> {
        let one = SPoly::one(&p.ring);
        El::quotient(p, one)
    }

    pub(super) fn quotient(n: SPoly, d: SPoly) -> R<El> {
        spend(&n, &d)?;
        if d.is_zero() {
            return Err("a denominator is zero");
        }
        spend_gcd(&n, &d)?;
        SFrac::new(n, d).map(El).map_err(|_| FAILED)
    }

    pub(super) fn lift(&self, ring: &Arc<PolyRing>) -> R<El> {
        if Arc::ptr_eq(&self.0.ring, ring) {
            return Ok(self.clone());
        }
        let (n, d) = (lifted(&self.0.numer, ring)?, lifted(&self.0.denom, ring)?);
        Ok(El(SFrac::raw(n, d)))
    }

    /// The element with `v**q` in place of the generator `v`.
    pub(super) fn spread(&self, v: usize, q: usize) -> R<El> {
        El::quotient(spread(self.numer(), v, q), spread(self.denom(), v, q))
    }

    pub(super) fn ring(&self) -> &Arc<PolyRing> {
        &self.0.ring
    }

    pub(super) fn numer(&self) -> &SPoly {
        &self.0.numer
    }

    pub(super) fn denom(&self) -> &SPoly {
        &self.0.denom
    }

    pub(super) fn is_zero(&self) -> bool {
        self.numer().is_zero()
    }

    pub(super) fn has(&self, v: usize) -> bool {
        has(self.numer(), v) || has(self.denom(), v)
    }

    pub(super) fn neg(&self) -> El {
        El(self.0.neg())
    }

    pub(super) fn add(&self, o: &El) -> R<El> {
        if self.is_zero() {
            return Ok(o.clone());
        }
        if o.is_zero() {
            return Ok(self.clone());
        }
        let (a, b) = (self.numer(), self.denom());
        let (c, d) = (o.numer(), o.denom());
        spend(a, d)?;
        spend(c, b)?;
        if b == d {
            return El::quotient(a.add(c), b.clone());
        }
        El::quotient(a.mul(d).add(&c.mul(b)), b.mul(d))
    }

    pub(super) fn sub(&self, o: &El) -> R<El> {
        self.add(&o.neg())
    }

    pub(super) fn mul(&self, o: &El) -> R<El> {
        if self.is_zero() || o.is_zero() {
            return Ok(El::zero(self.ring()));
        }
        spend(self.numer(), o.numer())?;
        spend(self.denom(), o.denom())?;
        // Each numerator with the other denominator: smaller than the products.
        let p = El::quotient(self.numer().clone(), o.denom().clone())?;
        let q = El::quotient(o.numer().clone(), self.denom().clone())?;
        El::quotient(p.numer().mul(q.numer()), p.denom().mul(q.denom()))
    }

    pub(super) fn inverse(&self) -> R<El> {
        El::quotient(self.denom().clone(), self.numer().clone())
    }

    pub(super) fn div(&self, o: &El) -> R<El> {
        self.mul(&o.inverse()?)
    }

    pub(super) fn pow(&self, n: i64) -> R<El> {
        if n.unsigned_abs() > 64 {
            return Err("an exponent is too large");
        }
        let base = if n < 0 { self.inverse()? } else { self.clone() };
        let mut r = El::one(self.ring());
        for _ in 0..n.unsigned_abs() {
            r = r.mul(&base)?;
        }
        Ok(r)
    }

    /// The value of a number, its real and imaginary part.
    pub(super) fn as_number(&self) -> Option<(BigRational, BigRational)> {
        if self.is_zero() {
            return Some((BigRational::zero(), BigRational::zero()));
        }
        if !self.numer().is_ground() || !self.denom().is_ground() {
            return None;
        }
        let (a, b) = gaussian(&self.numer().constant())?;
        let (c, d) = gaussian(&self.denom().constant())?;
        let n = &c * &c + &d * &d;
        Some(((&a * &c + &b * &d) / &n, (&b * &c - &a * &d) / &n))
    }

    pub(super) fn as_rational(&self) -> Option<BigRational> {
        self.as_number()
            .filter(|(_, i)| i.is_zero())
            .map(|(r, _)| r)
    }

    /// The value of an integer. One that is too large for any use is an error,
    /// so that it isn't taken for something else.
    pub(super) fn as_integer(&self) -> R<Option<i64>> {
        let Some(q) = self.as_rational().filter(BigRational::is_integer) else {
            return Ok(None);
        };
        let n = q.to_integer().to_i64();
        n.map(Some).ok_or("an integer is too large")
    }
}

/// Whether `p` has the generator `v`. One newer than the ring of `p` isn't in it.
pub(super) fn has(p: &SPoly, v: usize) -> bool {
    p.terms
        .iter()
        .any(|(m, _)| m.get(v).is_some_and(|&n| n > 0))
}

/// `p` with `v**q` in place of the generator `v`.
pub(super) fn spread(p: &SPoly, v: usize, q: usize) -> SPoly {
    let terms = p.terms.iter().map(|(m, c)| {
        let mut m = m.clone();
        if let Some(n) = m.get_mut(v) {
            *n *= q;
        }
        (m, c.clone())
    });
    SPoly::from_terms(&p.ring, terms)
}

/// The two rational numbers in an element of `QQ_I`.
pub(super) fn gaussian(c: &Coef) -> Option<(BigRational, BigRational)> {
    match c {
        Coef::GRat(z) => Some((**z).clone()),
        Coef::GInt(z) => Some((z.0.clone().into(), z.1.clone().into())),
        Coef::Rat(q) => Some((q.clone(), BigRational::zero())),
        Coef::Int(n) => Some((n.clone().into(), BigRational::zero())),
        _ => None,
    }
}

/// A polynomial as a constant and powers of irreducible ones over `Q(I)`, each
/// with the leading coefficient 1.
#[derive(Clone, Debug)]
pub(super) struct Factors {
    pub(super) unit: Coef,
    pub(super) powers: Vec<(SPoly, usize)>,
}

pub(super) fn factor(p: &SPoly) -> R<Factors> {
    if p.is_zero() {
        return Err("a factorization of zero");
    }
    let k = &p.ring.dom;
    let used: Vec<usize> = (0..p.ring.ngens()).filter(|&i| has(p, i)).collect();
    if used.is_empty() {
        return Ok(Factors {
            unit: p.lc(),
            powers: vec![],
        });
    }
    work::charge(64 * p.terms.len());
    if work::stop() {
        return Err(WORK);
    }
    // Only with the generators that occur: the algorithm is recursive.
    let symbols = used.iter().map(|&i| p.ring.symbols[i].clone()).collect();
    let small = PolyRing::new(symbols, k.clone());
    let terms = p
        .terms
        .iter()
        .map(|(m, c)| (used.iter().map(|&i| m[i]).collect(), c.clone()));
    let q = SPoly::from_terms(&small, terms);
    let (_, found) =
        dmp_factor_list(&q.to_dense(), used.len() - 1, k).map_err(|_| "a factorization failed")?;
    let mut powers = vec![];
    let mut product = SPoly::one(&p.ring);
    for (f, n) in found {
        let f = SPoly::from_dense(&small, &f);
        let terms = f.terms.iter().map(|(m, c)| {
            let mut all = vec![0; p.ring.ngens()];
            for (&i, &e) in used.iter().zip(m) {
                all[i] = e;
            }
            (all, c.clone())
        });
        let f = SPoly::from_terms(&p.ring, terms)
            .monic()
            .map_err(|_| FAILED)?;
        product = product.mul(&f.pow(n));
        powers.push((f, n));
    }
    let unit = p.lc();
    if product.mul_ground(&unit) != *p {
        return Err("a factorization failed");
    }
    Ok(Factors { unit, powers })
}

pub(super) fn exact_quotient(a: &SPoly, b: &SPoly) -> R<SPoly> {
    a.exquo(b).map_err(|_| FAILED)
}

pub(super) fn lcm(a: &SPoly, b: &SPoly) -> R<SPoly> {
    spend(a, b)?;
    a.lcm(b).map_err(|_| FAILED)
}

/// A polynomial in one generator: its coefficients from the constant one up,
/// without zeros at the end.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Up(pub(super) Vec<El>);

impl Up {
    pub(super) fn new(mut c: Vec<El>) -> Up {
        while c.last().is_some_and(El::is_zero) {
            c.pop();
        }
        Up(c)
    }

    pub(super) fn constant(e: El) -> Up {
        Up::new(vec![e])
    }

    /// `e*t**n`.
    pub(super) fn term(e: El, n: usize) -> Up {
        let mut c = vec![El::zero(e.ring()); n];
        c.push(e);
        Up::new(c)
    }

    /// `p` in its generator `v`.
    pub(super) fn of_poly(p: &SPoly, v: usize) -> R<Up> {
        let n = p.degree_in(v).unwrap_or(0);
        Ok(Up::new(
            (0..=n)
                .map(|i| El::poly(p.coeff_wrt(v, i)))
                .collect::<R<_>>()?,
        ))
    }

    /// `e` in the generator `v`, which isn't in its denominator.
    pub(super) fn of(e: &El, v: usize) -> R<Up> {
        if has(e.denom(), v) {
            return Err(FAILED);
        }
        let d = El::quotient(SPoly::one(e.ring()), e.denom().clone())?;
        Up::of_poly(e.numer(), v)?.scale(&d)
    }

    /// The element with `t` the generator `v` again.
    pub(super) fn el(&self, v: usize, ring: &Arc<PolyRing>) -> R<El> {
        let t = El::var(ring, v);
        let mut r = El::zero(ring);
        for c in self.0.iter().rev() {
            r = r.mul(&t)?.add(c)?;
        }
        Ok(r)
    }

    /// The degree, -1 for zero.
    pub(super) fn deg(&self) -> i64 {
        self.0.len() as i64 - 1
    }

    pub(super) fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn lc(&self) -> R<&El> {
        self.0.last().ok_or(FAILED)
    }

    pub(super) fn coeff(&self, n: i64, ring: &Arc<PolyRing>) -> El {
        let c = usize::try_from(n).ok().and_then(|n| self.0.get(n));
        c.cloned().unwrap_or_else(|| El::zero(ring))
    }

    pub(super) fn add(&self, o: &Up) -> R<Up> {
        let (long, short) = if self.0.len() >= o.0.len() {
            (self, o)
        } else {
            (o, self)
        };
        let mut c = long.0.clone();
        for (a, b) in c.iter_mut().zip(&short.0) {
            *a = a.add(b)?;
        }
        Ok(Up::new(c))
    }

    pub(super) fn neg(&self) -> Up {
        Up(self.0.iter().map(El::neg).collect())
    }

    pub(super) fn sub(&self, o: &Up) -> R<Up> {
        self.add(&o.neg())
    }

    pub(super) fn scale(&self, e: &El) -> R<Up> {
        Ok(Up::new(self.0.iter().map(|c| c.mul(e)).collect::<R<_>>()?))
    }

    pub(super) fn mul(&self, o: &Up) -> R<Up> {
        let mut r = Up(vec![]);
        for (i, a) in self.0.iter().enumerate().filter(|(_, a)| !a.is_zero()) {
            let mut c = vec![El::zero(a.ring()); i];
            c.extend(o.scale(a)?.0);
            r = r.add(&Up::new(c))?;
        }
        Ok(r)
    }

    /// Quotient and remainder.
    pub(super) fn div(&self, o: &Up) -> R<(Up, Up)> {
        let lead = o.lc()?.inverse()?;
        let (mut q, mut r) = (Up(vec![]), self.clone());
        while r.deg() >= o.deg() {
            let n = (r.deg() - o.deg()) as usize;
            let t = Up::term(r.lc()?.mul(&lead)?, n);
            let before = r.deg();
            r = r.sub(&t.mul(o)?)?;
            if r.deg() >= before {
                return Err(FAILED);
            }
            q = q.add(&t)?;
        }
        Ok((q, r))
    }

    pub(super) fn rem(&self, o: &Up) -> R<Up> {
        Ok(self.div(o)?.1)
    }

    fn monic(&self) -> R<Up> {
        self.scale(&self.lc()?.inverse()?)
    }

    pub(super) fn gcd(&self, o: &Up) -> R<Up> {
        let (mut a, mut b) = (self.clone(), o.clone());
        while !b.is_zero() {
            let r = a.rem(&b)?;
            // Monic remainders have smaller coefficients.
            a = b;
            b = if r.is_zero() { r } else { r.monic()? };
        }
        a.monic()
    }

    /// The inverse modulo `m`, which has no factor in common with it.
    pub(super) fn inverse_mod(&self, m: &Up) -> R<Up> {
        let one = El::one(m.lc()?.ring());
        let (mut a, mut b) = (m.clone(), self.rem(m)?);
        let (mut s, mut t) = (Up(vec![]), Up::constant(one));
        while b.deg() > 0 {
            let (q, r) = a.div(&b)?;
            let next = s.sub(&q.mul(&t)?)?;
            (a, b) = (b, r);
            (s, t) = (t, next);
        }
        if b.is_zero() {
            return Err("an element has no inverse");
        }
        t.scale(&b.lc()?.inverse()?)?.rem(m)
    }

    /// The derivative by `t`.
    pub(super) fn diff(&self) -> R<Up> {
        let c = self.0.iter().enumerate().skip(1);
        Ok(Up::new(
            c.map(|(n, c)| c.mul(&El::int(c.ring(), n as i64)?))
                .collect::<R<_>>()?,
        ))
    }
}

/// A rational number as a pair of integers in an [`El`].
pub(super) fn rational(ring: &Arc<PolyRing>, q: &BigRational) -> R<El> {
    El::number(ring, q.clone(), BigRational::from_integer(BigInt::zero()))
}
