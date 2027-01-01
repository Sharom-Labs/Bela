//! Sums of radicals times elements of a tower. The radicals are products of
//! roots of irreducible polynomials, and a sum has one term for each product.
use std::collections::BTreeMap;

use bela_polys::rings::SPoly;
use num_rational::BigRational;
use num_traits::{One as _, Zero as _};

use super::field::{El, R, lifted};

/// The exponents of the primes in a product of roots, each between 0 and 1.
pub(super) type Roots = Vec<(usize, BigRational)>;

#[derive(Clone, Debug)]
pub(super) struct Graded(pub(super) BTreeMap<Roots, El>);

/// An irreducible polynomial, or a prime number.
#[derive(Clone, Debug)]
pub(super) struct Prime {
    /// With the leading coefficient 1; a prime number as a constant.
    pub(super) poly: SPoly,
    /// Roots and logarithms are the ones of this number times `poly`.
    pub(super) unit: El,
}

impl Prime {
    pub(super) fn value(&self, ring: &std::sync::Arc<bela_polys::rings::PolyRing>) -> R<El> {
        El::poly(lifted(&self.poly, ring)?)?.mul(&self.unit.lift(ring)?)
    }
}

impl Graded {
    pub(super) fn of(e: El) -> Graded {
        Graded::term(vec![], e)
    }

    pub(super) fn term(roots: Roots, e: El) -> Graded {
        let mut r = BTreeMap::new();
        if !e.is_zero() {
            r.insert(roots, e);
        }
        Graded(r)
    }

    /// The element, if there is no radical.
    pub(super) fn plain(&self, zero: &El) -> R<El> {
        match self.0.iter().next() {
            None => Ok(zero.clone()),
            Some((k, e)) if k.is_empty() && self.0.len() == 1 => Ok(e.clone()),
            _ => Err("a radical is inside of another function"),
        }
    }

    pub(super) fn lift(&self, ring: &std::sync::Arc<bela_polys::rings::PolyRing>) -> R<Graded> {
        let terms = self.0.iter().map(|(k, e)| Ok((k.clone(), e.lift(ring)?)));
        Ok(Graded(terms.collect::<R<_>>()?))
    }

    pub(super) fn add(&self, o: &Graded) -> R<Graded> {
        let mut r = self.0.clone();
        for (k, e) in &o.0 {
            let sum = match r.get(k) {
                Some(a) => a.add(e)?,
                None => e.clone(),
            };
            if sum.is_zero() {
                r.remove(k);
            } else {
                r.insert(k.clone(), sum);
            }
        }
        Ok(Graded(r))
    }

    pub(super) fn mul(&self, o: &Graded, primes: &[Prime]) -> R<Graded> {
        let mut r = Graded(BTreeMap::new());
        for (k, a) in &self.0 {
            for (l, b) in &o.0 {
                let mut e = a.mul(b)?;
                let mut roots: BTreeMap<usize, BigRational> = k.iter().cloned().collect();
                for (p, n) in l {
                    *roots.entry(*p).or_insert_with(BigRational::zero) += n;
                }
                let mut key = vec![];
                for (p, n) in roots {
                    let whole = n.floor();
                    if whole.is_one() {
                        e = e.mul(&primes[p].value(e.ring())?)?;
                    }
                    let n = n - whole;
                    if !n.is_zero() {
                        key.push((p, n));
                    }
                }
                r = r.add(&Graded::term(key, e))?;
            }
        }
        Ok(r)
    }

    pub(super) fn inverse(&self, primes: &[Prime]) -> R<Graded> {
        let mut terms = self.0.iter();
        let (Some((k, e)), more) = (terms.next(), terms.next()) else {
            return Err("a denominator is zero");
        };
        if more.is_none() {
            let mut e = e.inverse()?;
            let mut key = vec![];
            for (p, n) in k {
                e = e.div(&primes[*p].value(e.ring())?)?;
                key.push((*p, BigRational::one() - n));
            }
            return Ok(Graded::term(key, e));
        }
        // Multiplied by the conjugate for one square root after the other.
        let half = BigRational::new(1.into(), 2.into());
        let Some((root, _)) = self.0.keys().flatten().next() else {
            return Err("a denominator is zero");
        };
        let has = |k: &Roots| k.iter().find(|(p, _)| p == root).map(|(_, n)| n.clone());
        if self.0.keys().filter_map(has).any(|n| n != half) {
            return Err("a root of higher order is in a denominator");
        }
        let conjugate = Graded(
            self.0
                .iter()
                .map(|(k, e)| {
                    (
                        k.clone(),
                        if has(k).is_some() { e.neg() } else { e.clone() },
                    )
                })
                .collect(),
        );
        let norm = self.mul(&conjugate, primes)?;
        conjugate.mul(&norm.inverse(primes)?, primes)
    }

    pub(super) fn pow(&self, n: i64, primes: &[Prime]) -> R<Graded> {
        if n.unsigned_abs() > 32 {
            return Err("an exponent is too large");
        }
        let base = if n < 0 {
            self.inverse(primes)?
        } else {
            self.clone()
        };
        let Some(e) = self.0.values().next() else {
            return if n > 0 {
                Ok(self.clone())
            } else {
                Err("a power of zero")
            };
        };
        let mut r = Graded::of(El::one(e.ring()));
        for _ in 0..n.unsigned_abs() {
            r = r.mul(&base, primes)?;
        }
        Ok(r)
    }
}
