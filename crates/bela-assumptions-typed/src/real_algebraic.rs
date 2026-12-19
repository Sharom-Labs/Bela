//! Exact ordering of real algebraic bounds. Polynomial factorization and
//! root isolation happen at admission, not during endpoint comparisons.

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use num_bigint::BigInt;
use num_rational::BigRational;
use bela_core::{Error, Result, interrupt};
use bela_polys::domain::{Coef, Dom};
use bela_polys_roots::{RealInterval, dup_count_real_roots, dup_isolate_real_roots_list_basis};

/// A distinct real root of an integer polynomial. The polynomial is reduced
/// to the primitive irreducible factor selecting the root, regardless of
/// whether the polynomial supplied by the caller was minimal.
#[derive(Clone, Debug)]
pub struct RealAlg {
    minpoly: Arc<Vec<BigInt>>,
    root_index: usize,
    location: Location,
}

// Isolating enclosures are not part of root identity. The canonical
// polynomial and its real root index name the value exactly.
impl PartialEq for RealAlg {
    fn eq(&self, other: &Self) -> bool {
        self.root_index == other.root_index && self.minpoly == other.minpoly
    }
}
impl Eq for RealAlg {}

impl Hash for RealAlg {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.minpoly.hash(state);
        self.root_index.hash(state);
    }
}

#[derive(Clone, Debug)]
enum Location {
    Rational(BigRational),
    Irrational(Box<RealInterval>),
}

/// A private refinement cursor, independent of the immutable endpoint.
#[derive(Clone, Debug)]
pub(crate) struct RootEnclosure(Location);

impl RootEnclosure {
    pub(crate) fn rational(q: BigRational) -> Self {
        Self(Location::Rational(q))
    }

    pub(crate) fn bounds(&self) -> (BigRational, BigRational) {
        match &self.0 {
            Location::Rational(q) => (q.clone(), q.clone()),
            Location::Irrational(i) => i.as_tuple(),
        }
    }

    pub(crate) fn refine(&mut self) {
        if let Location::Irrational(i) = &mut self.0 {
            **i = i.refine();
        }
    }
}

impl RealAlg {
    pub(crate) fn as_rational(&self) -> Option<&BigRational> {
        match &self.location {
            Location::Rational(q) => Some(q),
            Location::Irrational(_) => None,
        }
    }

    pub(crate) fn enclosure(&self) -> RootEnclosure {
        RootEnclosure(self.location.clone())
    }

    /// Select the zero-based `index` of the distinct real roots, from left
    /// to right. Coefficients are in descending degree order. Return `None`
    /// before factorization if the input exceeds either admission cap.
    pub fn try_from_root(
        coefficients: &[BigInt],
        index: usize,
        max_degree: Option<u32>,
        max_coefficient_bits: Option<u32>,
    ) -> Result<Option<Self>> {
        let leading = coefficients
            .iter()
            .position(|c| c.sign() != num_bigint::Sign::NoSign)
            .unwrap_or(coefficients.len());
        let coefficients = &coefficients[leading..];
        if coefficients.len() < 2 {
            return Err(Error::InvalidArgument(
                "expected a nonconstant integer polynomial".into(),
            ));
        }
        if max_degree.is_some_and(|cap| coefficients.len() - 1 > cap as usize)
            || max_coefficient_bits
                .is_some_and(|cap| coefficients.iter().any(|c| c.bits() > u64::from(cap)))
        {
            return Ok(None);
        }
        interrupt::check()?;
        let p: Vec<_> = coefficients.iter().cloned().map(Coef::Int).collect();
        let roots =
            dup_isolate_real_roots_list_basis(&[p], &Dom::ZZ, None, None, None, true, false)
                .map_err(|err| Error::Unsupported(err.to_string()))?;
        let root = roots
            .into_iter()
            .nth(index)
            .ok_or_else(|| Error::InvalidArgument("real root index out of range".into()))?;
        let (lo, hi) = root.interval;
        let (location, root_index) = if let [a, b] = root.basis.as_slice() {
            (Location::Rational(BigRational::new(-b, a.clone())), 0)
        } else {
            let p: Vec<_> = root.basis.iter().cloned().map(Coef::Int).collect();
            // The bounds are rational and this factor has no rational root.
            // Counting to the lower bound gives the index in the *minimal*
            // polynomial, independent of any other factors in the input.
            let idx = dup_count_real_roots(&p, &Dom::ZZ, None, Some(&lo))
                .map_err(|err| Error::Unsupported(err.to_string()))?;
            let interval = RealInterval::new(&lo, &hi, &root.basis)
                .map_err(|err| Error::Unsupported(err.to_string()))?;
            (Location::Irrational(Box::new(interval)), idx)
        };
        Ok(Some(Self {
            minpoly: root.basis,
            root_index,
            location,
        }))
    }

    /// Compare using the canonical polynomial and root index when possible,
    /// and separating rational enclosures otherwise. Distinct irreducible
    /// factors have no common root; every overlapping pair eventually separates.
    pub fn compare(&self, other: &Self) -> Result<Ordering> {
        if self.minpoly == other.minpoly {
            return Ok(self.root_index.cmp(&other.root_index));
        }
        match (&self.location, &other.location) {
            (Location::Rational(a), _) => Ok(other.compare_rational(a)?.reverse()),
            (_, Location::Rational(b)) => self.compare_rational(b),
            (Location::Irrational(a), Location::Irrational(b)) => {
                let (mut a, mut b) = (a.as_ref().clone(), b.as_ref().clone());
                loop {
                    interrupt::check()?;
                    if a.b() <= b.a() {
                        return Ok(Ordering::Less);
                    }
                    if b.b() <= a.a() {
                        return Ok(Ordering::Greater);
                    }
                    (a, b) = (a.refine(), b.refine());
                }
            }
        }
    }

    /// Exact floor and ceiling, for inward projection of a real bound onto
    /// the integer lattice. The two values are equal only at an integer.
    pub fn floor_ceil(&self) -> Result<(BigInt, BigInt)> {
        let mut interval = match &self.location {
            Location::Rational(q) => {
                return Ok((q.floor().to_integer(), q.ceil().to_integer()));
            }
            Location::Irrational(interval) => interval.as_ref().clone(),
        };
        let one = BigInt::from(1);
        loop {
            interrupt::check()?;
            // The irrational root lies *strictly* between the rational
            // bounds, so an integral upper bound cannot itself be its floor.
            let lo = interval.a().floor().to_integer();
            let hi = interval.b().ceil().to_integer() - &one;
            if lo == hi {
                return Ok((lo, hi + one));
            }
            interval = interval.refine();
        }
    }

    /// Compare with an exact rational endpoint. An irrational root cannot
    /// equal either end of a rational enclosure.
    pub fn compare_rational(&self, other: &BigRational) -> Result<Ordering> {
        let mut interval = match &self.location {
            Location::Rational(r) => return Ok(r.cmp(other)),
            Location::Irrational(interval) => interval.as_ref().clone(),
        };
        loop {
            interrupt::check()?;
            if &interval.b() <= other {
                return Ok(Ordering::Less);
            }
            if &interval.a() >= other {
                return Ok(Ordering::Greater);
            }
            interval = interval.refine();
        }
    }
}

#[cfg(test)]
mod tests;
