//! Sparse polynomials whose exponents are arbitrary-size integers, for
//! SymPy's `PolyElement.cancel` when a monomial doesn't fit the machine
//! word exponents of [`SPoly`] (SymPy's monomials are Python ints).
//!
//! Only the steps that never depend on the size of the exponents are done
//! here: the zero and single-term GCD shortcuts of `cofactors`, and
//! `deflate`. When the deflated polynomials fit [`SPoly`], `f._gcd(g)` runs
//! there and the result is inflated back. Otherwise SymPy evaluates
//! generators at integers or builds dense lists of the full degree, which
//! doesn't finish, and [`BigPoly::cancel`] returns `None`.

use std::sync::Arc;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed as _, ToPrimitive as _, Zero as _};

use super::{Monom, PolyRing, SPoly, TermMap};
use crate::domain::{Coef, PResult};
use crate::orderings::MonomialOrder;

mod coprime;
mod ordered;

/// A monomial with arbitrary-size signed integer exponents. Negative
/// powers retain native Laurent storage; machine-polynomial conversion
/// remains fallible and accepts only nonnegative exponents.
pub type BigMonom = Vec<BigInt>;

/// A `PolyElement` of a lex-ordered `ring` with arbitrary-size exponents.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct BigPoly {
    pub ring: Arc<PolyRing>,
    pub terms: TermMap<BigMonom>,
}

impl BigPoly {
    /// `ring.from_dict(terms)`, dropping zeros.
    pub fn from_terms(
        ring: &Arc<PolyRing>,
        terms: impl IntoIterator<Item = (BigMonom, Coef)>,
    ) -> Self {
        debug_assert!(ring.order == MonomialOrder::Lex);
        let k = &ring.dom;
        let mut out = TermMap::<BigMonom>::for_dom(k);
        for (m, c) in terms {
            out.iadd(k, m, c);
        }
        BigPoly {
            ring: ring.clone(),
            terms: out,
        }
    }

    fn new_like(&self, terms: impl IntoIterator<Item = (BigMonom, Coef)>) -> Self {
        BigPoly::from_terms(&self.ring, terms)
    }

    pub fn one(ring: &Arc<PolyRing>) -> Self {
        BigPoly::from_terms(ring, [(vec![BigInt::zero(); ring.ngens()], ring.dom.one())])
    }

    pub fn zero(ring: &Arc<PolyRing>) -> Self {
        BigPoly::from_terms(ring, [])
    }

    /// Terms in the ring's lexicographic printing order.
    pub fn ordered_terms(&self) -> Vec<(BigMonom, Coef)> {
        self.terms
            .iter()
            .rev()
            .map(|(m, c)| (m.clone(), c.clone()))
            .collect()
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// Promote a machine-word polynomial without changing coefficient order.
    pub fn from_small(p: &SPoly) -> Self {
        Self::from_terms(
            &p.ring,
            p.terms
                .in_order()
                .map(|(m, c)| (m.iter().map(|&e| BigInt::from(e)).collect(), c.clone())),
        )
    }

    /// Convert storage only, without invoking a degree-sized algorithm.
    pub fn to_machine(&self) -> Option<SPoly> {
        let terms = self
            .terms
            .in_order()
            .map(|(m, c)| {
                let exponents: Option<Monom> = m
                    .iter()
                    .map(|e| {
                        e.to_u64()
                            .filter(|&v| v <= MAX_EXPONENT)
                            .and_then(|v| usize::try_from(v).ok())
                    })
                    .collect();
                Some((exponents?, c.clone()))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(SPoly::from_terms(&self.ring, terms))
    }

    pub fn ground(ring: &Arc<PolyRing>, coefficient: Coef) -> Self {
        Self::from_terms(ring, [(vec![BigInt::zero(); ring.ngens()], coefficient)])
    }

    pub fn is_one(&self) -> bool {
        self.is_ground() && self.ring.dom.is_one(&self.constant())
    }

    pub fn cmp_key(&self, other: &Self) -> std::cmp::Ordering {
        self.terms.len().cmp(&other.terms.len()).then_with(|| {
            for ((a, ca), (b, cb)) in self.terms.iter().rev().zip(other.terms.iter().rev()) {
                let order = a
                    .cmp(b)
                    .then_with(|| super::coef_cmp(&self.ring.dom, ca, cb));
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
            }
            std::cmp::Ordering::Equal
        })
    }

    pub fn is_generator(&self) -> bool {
        self.terms.len() == 1
            && self.terms.iter().all(|(m, c)| {
                self.ring.dom.is_one(c)
                    && m.iter().all(|e| !e.is_negative())
                    && m.iter().sum::<BigInt>() == BigInt::from(1u8)
            })
    }

    pub fn is_monomial(&self) -> bool {
        self.is_zero() || (self.terms.len() == 1 && self.ring.dom.is_one(&self.lc()))
    }

    pub fn is_linear(&self) -> bool {
        self.terms
            .keys()
            .all(|m| m.iter().sum::<BigInt>() <= BigInt::from(1u8))
    }

    pub fn is_quadratic(&self) -> bool {
        self.terms
            .keys()
            .all(|m| m.iter().sum::<BigInt>() <= BigInt::from(2u8))
    }

    pub fn content(&self) -> Coef {
        let k = &self.ring.dom;
        self.terms.values().fold(k.zero(), |a, c| k.gcd(&a, c))
    }

    pub fn is_ground(&self) -> bool {
        self.terms.keys().all(|m| m.iter().all(BigInt::is_zero))
    }

    pub fn constant(&self) -> Coef {
        self.terms
            .get(&vec![BigInt::zero(); self.ring.ngens()])
            .cloned()
            .unwrap_or_else(|| self.ring.dom.zero())
    }

    pub fn add(&self, other: &Self) -> Self {
        debug_assert_eq!(self.ring, other.ring);
        let mut result = self.clone();
        for (m, c) in other.terms.in_order() {
            result.terms.iadd(&self.ring.dom, m.clone(), c.clone());
        }
        result
    }

    pub fn sub(&self, other: &Self) -> Self {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &Self) -> Self {
        debug_assert_eq!(self.ring, other.ring);
        let mut result = Self::zero(&self.ring);
        let k = &self.ring.dom;
        for (a, ca) in self.terms.in_order() {
            for (b, cb) in other.terms.in_order() {
                let monom = a.iter().zip(b).map(|(x, y)| x + y).collect();
                result.terms.accumulate(k, monom, k.mul(ca, cb));
            }
        }
        result.terms.retain(|_, c| !c.is_zero());
        result
    }

    pub fn pow(&self, mut exponent: usize) -> Self {
        if self.terms.tracks_order() {
            return self.pow_ordered(exponent);
        }
        let mut result = Self::one(&self.ring);
        let mut base = self.clone();
        while exponent != 0 {
            if exponent & 1 != 0 {
                result = result.mul(&base);
            }
            exponent >>= 1;
            if exponent != 0 {
                base = base.mul(&base);
            }
        }
        result
    }

    pub fn quo_ground(&self, coefficient: &Coef) -> PResult<Self> {
        let k = &self.ring.dom;
        if coefficient.is_zero() {
            return Err(crate::domain::PolyError::ZeroDivision);
        }
        let mut terms = vec![];
        for (m, c) in self.terms.in_order() {
            if k.is_field() || k.rem(c, coefficient)?.is_zero() {
                terms.push((m.clone(), k.quo(c, coefficient)?));
            }
        }
        Ok(self.new_like(terms))
    }

    pub fn trunc_ground(&self, coefficient: &Coef) -> PResult<Self> {
        if coefficient.is_zero() {
            return Err(crate::domain::PolyError::ZeroDivision);
        }
        let terms = self
            .terms
            .in_order()
            .map(|(m, c)| {
                Ok((
                    m.clone(),
                    super::trunc_ground_coefficient(&self.ring.dom, c, coefficient)?,
                ))
            })
            .collect::<PResult<Vec<_>>>()?;
        Ok(self.new_like(terms))
    }

    pub fn gcd(&self, other: &Self) -> PResult<Self> {
        self.cofactors(other)?.map(|(g, _, _)| g).ok_or_else(|| {
            crate::domain::PolyError::NotImplemented(
                "polynomial GCD requires an unbounded dense degree".into(),
            )
        })
    }

    pub fn lcm(&self, other: &Self) -> PResult<Self> {
        if self.is_zero() || other.is_zero() {
            if self.ring != other.ring {
                return Err(crate::domain::PolyError::Value(
                    "self and f must have the same ring".into(),
                ));
            }
            return Ok(Self::zero(&self.ring));
        }
        let k = &self.ring.dom;
        let primitive = |p: &Self| -> PResult<(Coef, Self)> {
            let content = p.terms.values().fold(k.zero(), |c, value| k.gcd(&c, value));
            if k.is_one(&content) || p.is_zero() {
                Ok((content, p.clone()))
            } else {
                Ok((content.clone(), p.quo_ground(&content)?))
            }
        };
        if k.is_field() {
            let h = self.mul(other).div(&self.gcd(other)?)?.0;
            return if h.is_zero() {
                Ok(h)
            } else {
                h.quo_ground(&h.lc())
            };
        }
        let (a, f) = primitive(self)?;
        let (b, g) = primitive(other)?;
        let h = f.mul(&g).div(&f.gcd(&g)?)?.0;
        Ok(h.mul_ground(&k.lcm(&a, &b)))
    }

    /// Sparse long division; storage grows with the quotient, not the degree.
    pub fn div(&self, divisor: &Self) -> PResult<(Self, Self)> {
        Ok(self
            .div_with_limit(divisor, None)?
            .expect("unlimited division"))
    }

    fn div_with_limit(
        &self,
        divisor: &Self,
        limit: Option<usize>,
    ) -> PResult<Option<(Self, Self)>> {
        if divisor.is_zero() {
            return Err(crate::domain::PolyError::ZeroDivision);
        }
        if limit.is_some()
            && (divisor.terms.len() > 128
                || !divisor.terms.values().all(coprime::coefficient_bounded))
        {
            return Ok(None);
        }
        let mut quotient = Self::zero(&self.ring);
        let mut remainder = Self::zero(&self.ring);
        let mut pending = self.clone();
        let k = &self.ring.dom;
        let (dm, dc) = divisor.terms.iter().next_back().expect("nonzero divisor");
        let mut steps = 0;
        while let Some((monom, coefficient)) = pending.terms.iter().next_back() {
            if limit.is_some()
                && (pending.terms.len() > 128
                    || !pending.terms.values().all(coprime::coefficient_bounded))
            {
                return Ok(None);
            }
            if limit.is_some_and(|limit| steps >= limit) {
                return Ok(None);
            }
            steps += 1;
            let monom = monom.clone();
            let coefficient = coefficient.clone();
            let divisible = monom.iter().zip(dm).all(|(a, b)| a >= b)
                && (k.is_field() || k.rem(&coefficient, dc)?.is_zero());
            if divisible {
                let delta: BigMonom = monom.iter().zip(dm).map(|(a, b)| a - b).collect();
                let value = k.quo(&coefficient, dc)?;
                quotient.terms.iadd(k, delta.clone(), value.clone());
                let negative = k.neg(&value);
                for (m, c) in divisor.terms.in_order() {
                    let shifted = m.iter().zip(&delta).map(|(a, b)| a + b).collect();
                    pending.terms.iadd(k, shifted, k.mul(c, &negative));
                }
            } else {
                pending.terms.remove(&monom);
                remainder.terms.iadd(k, monom, coefficient);
            }
        }
        Ok(Some((quotient, remainder)))
    }

    /// `f.LC` (lex order: the largest monomial).
    pub fn lc(&self) -> Coef {
        self.terms
            .iter()
            .next_back()
            .map_or_else(|| self.ring.dom.zero(), |(_, c)| c.clone())
    }

    pub fn neg(&self) -> Self {
        let k = &self.ring.dom;
        self.new_like(self.terms.in_order().map(|(m, c)| (m.clone(), k.neg(c))))
    }

    pub fn mul_ground(&self, x: &Coef) -> Self {
        if x.is_zero() {
            return BigPoly::zero(&self.ring);
        }
        let k = &self.ring.dom;
        self.new_like(self.terms.in_order().map(|(m, c)| (m.clone(), k.mul(c, x))))
    }

    /// Reorder generators and convert ground coefficients without narrowing.
    pub fn set_ring(&self, new: &Arc<PolyRing>) -> PResult<Self> {
        if *self.ring == **new {
            return Ok(self.clone());
        }
        let mut terms = vec![];
        for (m, c) in self.terms.in_order() {
            let mut monom = vec![BigInt::zero(); new.ngens()];
            for (j, generator) in self.ring.symbols.iter().enumerate() {
                match new.symbols.iter().position(|g| g == generator) {
                    Some(i) => monom[i] = m[j].clone(),
                    None if m[j].is_zero() => {}
                    None => {
                        return Err(crate::domain::PolyError::Other(
                            "unable to drop generators".into(),
                        ));
                    }
                }
            }
            terms.push((monom, new.dom.convert_from(c, &self.ring.dom)?));
        }
        Ok(BigPoly::from_terms(new, terms))
    }

    /// `f.clear_denoms()` (see [`SPoly::clear_denoms`]).
    fn clear_denoms(&self) -> (Coef, Self) {
        let k = &self.ring.dom;
        if !k.is_field() || !k.has_assoc_ring() {
            return (k.one(), self.clone());
        }
        let ring = k.get_ring();
        let mut common = ring.one();
        for c in self.terms.values() {
            common = ring.lcm(&common, &k.denom(c).to_ring());
        }
        let cq = k.convert_from(&common, &ring).expect("ZZ into QQ");
        (common, self.mul_ground(&cq))
    }

    /// `f.cancel(g)` (see [`SPoly::cancel`]), or `None` when SymPy's GCD
    /// would need the full degrees.
    pub fn cancel(&self, g: &BigPoly) -> PResult<Option<(BigPoly, BigPoly)>> {
        let ring = &self.ring;
        if self.is_zero() {
            return Ok(Some((self.clone(), BigPoly::one(ring))));
        }
        let k = &ring.dom;
        let (p, q) = if !(k.is_field() && k.has_assoc_ring()) {
            let Some((_, p, q)) = self.cofactors(g)? else {
                return Ok(None);
            };
            (p, q)
        } else {
            let zr = PolyRing::with_order(ring.symbols.clone(), k.get_ring(), ring.order);
            let (cq, f) = self.clear_denoms();
            let (cp, g) = g.clear_denoms();
            let (f, g) = (f.set_ring(&zr)?, g.set_ring(&zr)?);
            let Some((_, p, q)) = f.cofactors(&g)? else {
                return Ok(None);
            };
            let zz = &zr.dom;
            let h = zz.gcd(&cp, &cq);
            let (cp, cq) = (zz.quo(&cp, &h)?, zz.quo(&cq, &h)?);
            let (p, q) = (p.set_ring(ring)?, q.set_ring(ring)?);
            (
                p.mul_ground(&k.convert_from(&cp, zz)?),
                q.mul_ground(&k.convert_from(&cq, zz)?),
            )
        };
        let u = k.canonical_unit(&q.lc());
        Ok(Some(if k.is_one(&u) {
            (p, q)
        } else if k.is_one(&k.neg(&u)) {
            (p.neg(), q.neg())
        } else {
            (p.mul_ground(&u), q.mul_ground(&u))
        }))
    }

    /// `f.cofactors(g)` (see [`SPoly::cofactors`]).
    #[allow(clippy::type_complexity)]
    pub(crate) fn cofactors(&self, g: &BigPoly) -> PResult<Option<(BigPoly, BigPoly, BigPoly)>> {
        if self.is_zero() && g.is_zero() {
            let z = BigPoly::zero(&self.ring);
            return Ok(Some((z.clone(), z.clone(), z)));
        }
        if self.is_zero() {
            return Ok(Some(g.gcd_zero()));
        }
        if g.is_zero() {
            let (h, cfg, cff) = self.gcd_zero();
            return Ok(Some((h, cff, cfg)));
        }
        if self.terms.len() == 1 {
            return self.gcd_monom(g).map(Some);
        }
        if g.terms.len() == 1 {
            let (h, cfg, cff) = g.gcd_monom(self)?;
            return Ok(Some((h, cff, cfg)));
        }
        if self.proven_coprime(g)? {
            let c = self.ring.dom.gcd(&self.content(), &g.content());
            return Ok(Some((
                Self::ground(&self.ring, c.clone()),
                self.quo_ground(&c)?,
                g.quo_ground(&c)?,
            )));
        }
        let (j, f, g) = self.deflate(g);
        let (Some(f), Some(g)) = (f.to_small(), g.to_small()) else {
            return Ok(None);
        };
        let (h, cff, cfg) = f.gcd_raw(&g)?;
        Ok(Some((
            BigPoly::inflate(&h, &j),
            BigPoly::inflate(&cff, &j),
            BigPoly::inflate(&cfg, &j),
        )))
    }

    /// `g._gcd_zero(f)` with `f = 0`.
    fn gcd_zero(&self) -> (BigPoly, BigPoly, BigPoly) {
        let (one, zero) = (BigPoly::one(&self.ring), BigPoly::zero(&self.ring));
        if self.ring.dom.is_nonnegative(&self.lc()) {
            (self.clone(), zero, one)
        } else {
            (self.neg(), zero, one.neg())
        }
    }

    /// `f._gcd_monom(g)` for a single-term `f`.
    fn gcd_monom(&self, g: &BigPoly) -> PResult<(BigPoly, BigPoly, BigPoly)> {
        let k = &self.ring.dom;
        let (mf, cf) = self
            .terms
            .iter()
            .next()
            .map(|(m, c)| (m.clone(), c.clone()))
            .unwrap();
        let (mut mg_, mut cg_) = (mf.clone(), cf.clone());
        for (mg, cg) in &g.terms {
            mg_ = mg_.iter().zip(mg).map(|(a, b)| a.min(b).clone()).collect();
            cg_ = k.gcd(&cg_, cg);
        }
        let div = |a: &BigMonom| -> BigMonom { a.iter().zip(&mg_).map(|(x, y)| x - y).collect() };
        let h = self.new_like([(mg_.clone(), cg_.clone())]);
        let cff = self.new_like([(div(&mf), k.quo(&cf, &cg_)?)]);
        let mut t = vec![];
        for (mg, cg) in g.terms.in_order() {
            t.push((div(mg), k.quo(cg, &cg_)?));
        }
        Ok((h, cff, self.new_like(t)))
    }

    /// `f.deflate(g)`: `(J, f', g')`.
    fn deflate(&self, g: &BigPoly) -> (BigMonom, BigPoly, BigPoly) {
        let n = self.ring.ngens();
        let mut j = vec![BigInt::zero(); n];
        for p in [self, g] {
            for m in p.terms.keys() {
                for (i, e) in m.iter().enumerate() {
                    j[i] = j[i].gcd(e);
                }
            }
        }
        for b in j.iter_mut() {
            if b.is_zero() {
                *b = BigInt::from(1u8);
            }
        }
        let defl = |p: &BigPoly| {
            p.new_like(
                p.terms
                    .in_order()
                    .map(|(m, c)| (m.iter().zip(&j).map(|(a, b)| a / b).collect(), c.clone())),
            )
        };
        let (f, g) = (defl(self), defl(g));
        (j, f, g)
    }

    /// `f.inflate(J)` of a machine-word polynomial.
    fn inflate(p: &SPoly, j: &[BigInt]) -> BigPoly {
        BigPoly::from_terms(
            &p.ring,
            p.terms.in_order().map(|(m, c)| {
                (
                    m.iter().zip(j).map(|(a, b)| BigInt::from(*a) * b).collect(),
                    c.clone(),
                )
            }),
        )
    }

    /// This polynomial as an [`SPoly`], when every exponent is at most
    /// [`MAX_SMALL_EXPONENT`].
    pub fn to_small(&self) -> Option<SPoly> {
        // In monomial order: the GCD of an inexact domain goes through dense
        // polynomials, which do not depend on the insertion order.
        let mut terms = vec![];
        for (m, c) in &self.terms {
            let sm: Option<Monom> = m
                .iter()
                .map(|e| {
                    e.to_u64()
                        .filter(|&v| v <= MAX_SMALL_EXPONENT)
                        .map(|v| v as usize)
                })
                .collect();
            terms.push((sm?, c.clone()));
        }
        Some(SPoly {
            ring: self.ring.clone(),
            terms: super::TermMap::from_ordered(&self.ring.dom, terms),
        })
    }
}

/// The largest exponent [`BigPoly::to_small`] hands to the machine-word
/// algorithms (whose dense steps allocate one coefficient per degree).
pub const MAX_SMALL_EXPONENT: u64 = 1 << 24;

/// The largest exponent the machine-word monomials of an [`SPoly`] built
/// outside this crate's algorithms may take: sums and products past it
/// would wrap, so callers check them first ([`SPoly::check_mul`],
/// [`SPoly::check_pow`]).
pub const MAX_EXPONENT: u64 = i64::MAX as u64;

/// `NotImplementedError` for an exponent past [`MAX_EXPONENT`].
pub fn too_large(e: impl std::fmt::Display) -> crate::domain::PolyError {
    crate::domain::PolyError::NotImplemented(format!(
        "exponent {e} is too large for bela's polynomials"
    ))
}

impl SPoly {
    /// The largest exponent of each generator.
    pub fn max_exponents(&self) -> Vec<u64> {
        let mut out = vec![0u64; self.ring.ngens()];
        for m in self.terms.keys() {
            for (o, &e) in out.iter_mut().zip(m) {
                *o = (*o).max(e as u64);
            }
        }
        out
    }

    /// Fail unless every exponent of `self * m` (for each monomial `m` of
    /// exponents at most `other`) stays within [`MAX_EXPONENT`].
    pub fn check_mul_monom(&self, other: &[u64]) -> PResult<()> {
        for (a, b) in self.max_exponents().iter().zip(other) {
            match a.checked_add(*b) {
                Some(s) if s <= MAX_EXPONENT => {}
                _ => return Err(too_large(BigInt::from(*a) + BigInt::from(*b))),
            }
        }
        Ok(())
    }

    /// Fail unless every exponent of `self * g` fits (see
    /// [`Self::check_mul_monom`]).
    pub fn check_mul(&self, g: &SPoly) -> PResult<()> {
        if self.is_zero() || g.is_zero() {
            return Ok(());
        }
        self.check_mul_monom(&g.max_exponents())
    }

    /// Fail unless every exponent of `self**n` fits.
    pub fn check_pow(&self, n: u64) -> PResult<()> {
        if self.is_zero() {
            return Ok(());
        }
        for a in self.max_exponents() {
            match a.checked_mul(n) {
                Some(s) if s <= MAX_EXPONENT => {}
                _ => return Err(too_large(BigInt::from(a) * BigInt::from(n))),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "big/laurent_tests.rs"]
mod laurent_tests;
