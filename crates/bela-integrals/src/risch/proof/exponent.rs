//! Exponents, as elements of a tower plus constant multiples of logarithms of
//! primes, and integer bases for a list of them.
use std::collections::BTreeMap;
use std::sync::Arc;

use bela_polys::domain::Coef;
use bela_polys::rings::{PolyRing, SPoly};
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};

use super::decide::has_any;
use super::field::{El, R, exact_quotient, gaussian, lcm};

/// `plain + sum(c*log(p))` for the primes `p` by their numbers.
#[derive(Clone, Debug)]
pub(super) struct Exponent {
    pub(super) plain: El,
    pub(super) logs: BTreeMap<usize, El>,
}

impl Exponent {
    pub(super) fn zero(ring: &Arc<PolyRing>) -> Exponent {
        Exponent::of(El::zero(ring))
    }

    pub(super) fn of(plain: El) -> Exponent {
        Exponent {
            plain,
            logs: BTreeMap::new(),
        }
    }

    pub(super) fn add_log(&mut self, p: usize, c: &El) -> R<()> {
        let sum = match self.logs.get(&p) {
            Some(a) => a.add(c)?,
            None => c.clone(),
        };
        if sum.is_zero() {
            self.logs.remove(&p);
        } else {
            self.logs.insert(p, sum);
        }
        Ok(())
    }

    pub(super) fn add(&mut self, o: &Exponent) -> R<()> {
        self.plain = self.plain.add(&o.plain)?;
        for (p, c) in &o.logs {
            self.add_log(*p, c)?;
        }
        Ok(())
    }

    pub(super) fn scale(&self, k: &El) -> R<Exponent> {
        let mut r = Exponent::of(self.plain.mul(k)?);
        for (p, c) in &self.logs {
            r.add_log(*p, &c.mul(k)?)?;
        }
        Ok(r)
    }

    pub(super) fn lift(&self, ring: &Arc<PolyRing>) -> R<Exponent> {
        let logs = self.logs.iter().map(|(p, c)| Ok((*p, c.lift(ring)?)));
        Ok(Exponent {
            plain: self.plain.lift(ring)?,
            logs: logs.collect::<R<_>>()?,
        })
    }
}

/// The rational number in the constant coefficient of `e`.
pub(super) fn rational_part(e: &El) -> BigRational {
    if !e.denom().is_ground() || e.is_zero() {
        return BigRational::zero();
    }
    let none = vec![0; e.ring().ngens()];
    let Some(c) = e.numer().terms.iter().find(|(m, _)| **m == none) else {
        return BigRational::zero();
    };
    let value =
        |c: &Coef| gaussian(c).unwrap_or_else(|| (BigRational::zero(), BigRational::zero()));
    let ((a, b), (c, d)) = (value(c.1), value(&e.denom().constant()));
    let n = &c * &c + &d * &d;
    (a * &c + b * &d) / n
}

/// A coordinate: whether it is free of monomials, the prime of a logarithm,
/// the exponents of the product of generators, and whether it is the imaginary
/// part.
type Coordinate = (bool, Option<usize>, Vec<usize>, bool);

/// A basis of all integer combinations of `exponents`, and the coefficients of
/// each one in it. The elements free of the generators in `monomials` and of
/// the primes that aren't in `constant` are the last ones.
pub(super) fn integer_basis(
    exponents: &[Exponent],
    monomials: &[usize],
    constant: impl Fn(usize) -> bool,
    ring: &Arc<PolyRing>,
) -> R<(Vec<Exponent>, Vec<Vec<i64>>)> {
    // The denominator for each part.
    let mut common: BTreeMap<Option<usize>, SPoly> = BTreeMap::new();
    let parts = |e: &Exponent| -> Vec<(Option<usize>, El)> {
        let logs = e.logs.iter().map(|(p, c)| (Some(*p), c.clone()));
        logs.chain([(None, e.plain.clone())]).collect()
    };
    for (key, e) in exponents.iter().flat_map(parts) {
        let d = common.entry(key).or_insert_with(|| SPoly::one(ring));
        *d = lcm(d, e.denom())?;
    }
    let mut rows: Vec<BTreeMap<Coordinate, BigRational>> = vec![];
    for exponent in exponents {
        let mut row = BTreeMap::new();
        for (key, e) in parts(exponent) {
            let d = &common[&key];
            let n = e.numer().mul(&exact_quotient(d, e.denom())?);
            for (m, c) in n.terms.iter() {
                let free = key.is_none_or(&constant)
                    && monomials.iter().all(|&v| m[v] == 0)
                    && !has_any(d, monomials);
                let (re, im) = gaussian(c).ok_or("a coefficient isn't a number")?;
                for (value, imaginary) in [(re, false), (im, true)] {
                    if !value.is_zero() {
                        row.insert((free, key, m.clone(), imaginary), value);
                    }
                }
            }
        }
        rows.push(row);
    }
    let mut coordinates: Vec<Coordinate> = rows.iter().flat_map(|r| r.keys().cloned()).collect();
    coordinates.sort();
    coordinates.dedup();
    let denominator = rows
        .iter()
        .flat_map(|r| r.values())
        .fold(BigInt::one(), |a, q| a.lcm(q.denom()));
    let whole: Vec<Vec<BigInt>> = rows
        .iter()
        .map(|r| {
            let value = |k| r.get(k).map(|q| (q * &denominator).to_integer());
            coordinates
                .iter()
                .map(|k| value(k).unwrap_or_default())
                .collect()
        })
        .collect();

    // The echelon form over the integers.
    let mut basis = whole.clone();
    let mut pivots = vec![];
    for column in 0..coordinates.len() {
        let r = pivots.len();
        loop {
            let nonzero = (r..basis.len()).filter(|&i| !basis[i][column].is_zero());
            let Some(least) = nonzero.min_by_key(|&i| basis[i][column].abs()) else {
                break;
            };
            basis.swap(r, least);
            let pivot = basis[r].clone();
            let mut done = true;
            for row in basis.iter_mut().skip(r + 1) {
                let k = row[column].div_floor(&pivot[column]);
                if !k.is_zero() {
                    row.iter_mut().zip(&pivot).for_each(|(e, p)| *e -= &k * p);
                }
                done &= row[column].is_zero();
            }
            if done {
                if basis[r][column].is_negative() {
                    basis[r].iter_mut().for_each(|e| *e = -&*e);
                }
                pivots.push(column);
                break;
            }
        }
    }
    basis.truncate(pivots.len());

    let mut coefficients = vec![];
    for row in &whole {
        let mut rest = row.clone();
        let mut found = vec![];
        for (b, &column) in basis.iter().zip(&pivots) {
            let (k, r) = rest[column].div_rem(&b[column]);
            if !r.is_zero() {
                return Err("an integer basis is wrong");
            }
            rest.iter_mut().zip(b).for_each(|(e, p)| *e -= &k * p);
            found.push(i64::try_from(&k).map_err(|_| "an exponent is too large")?);
        }
        if rest.iter().any(|e| !e.is_zero()) {
            return Err("an integer basis is wrong");
        }
        coefficients.push(found);
    }
    let mut elements = vec![];
    for row in &basis {
        let mut parts: BTreeMap<Option<usize>, SPoly> = BTreeMap::new();
        for ((_, key, m, imaginary), n) in coordinates.iter().zip(row) {
            if n.is_zero() {
                continue;
            }
            let q = BigRational::new(n.clone(), denominator.clone());
            let c = if *imaginary {
                (BigRational::zero(), q)
            } else {
                (q, BigRational::zero())
            };
            parts
                .entry(*key)
                .or_insert_with(|| SPoly::zero(ring))
                .iadd_term(m.clone(), Coef::GRat(Box::new(c)));
        }
        let mut e = Exponent::zero(ring);
        for (key, n) in parts {
            let value = El::quotient(n, common[&key].clone())?;
            match key {
                None => e.plain = value,
                Some(p) => e.add_log(p, &value)?,
            }
        }
        elements.push(e);
    }
    Ok((elements, coefficients))
}
