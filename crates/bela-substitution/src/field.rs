//! Univariate polynomials over the integers modulo a prime, where candidates
//! are tried, and over the exact field, where the answer is found.
//!
//! Polynomials have their highest coefficient first and no leading zeros, as
//! in `bela_polys`.
use bela_polys::densearith::{dup_add, dup_div, dup_mul, dup_sub};
use bela_polys::domain::{Coef, Dom};
use bela_polys::euclidtools::dup_gcd;
use num_bigint::BigInt;
use num_traits::ToPrimitive as _;

pub(crate) type Poly<F> = Vec<<F as Field>::Element>;

/// A field with its polynomials. `None` stands for a division by zero, or for
/// more work than is allowed.
pub(crate) trait Field {
    type Element: Clone + PartialEq;

    fn integer(&self, n: i64) -> Self::Element;
    fn is_zero(&self, a: &Self::Element) -> bool;
    fn sub(&self, a: &Self::Element, b: &Self::Element) -> Self::Element;
    fn mul(&self, a: &Self::Element, b: &Self::Element) -> Self::Element;
    fn quotient(&self, a: &Self::Element, b: &Self::Element) -> Option<Self::Element>;

    fn poly_add(&self, a: &Poly<Self>, b: &Poly<Self>) -> Poly<Self>;
    fn poly_sub(&self, a: &Poly<Self>, b: &Poly<Self>) -> Poly<Self>;
    fn poly_mul(&self, a: &Poly<Self>, b: &Poly<Self>) -> Poly<Self>;
    fn poly_div(&self, a: &Poly<Self>, b: &Poly<Self>) -> Option<(Poly<Self>, Poly<Self>)>;
    fn poly_gcd(&self, a: &Poly<Self>, b: &Poly<Self>) -> Option<Poly<Self>>;

    fn unit(&self) -> Poly<Self> {
        vec![self.integer(1)]
    }

    /// `c*x**degree`.
    fn monomial(&self, c: Self::Element, degree: usize) -> Poly<Self> {
        if self.is_zero(&c) {
            return vec![];
        }
        let mut p = vec![self.integer(0); degree + 1];
        p[0] = c;
        p
    }

    fn scaled(&self, a: &Poly<Self>, c: &Self::Element) -> Poly<Self> {
        if self.is_zero(c) {
            return vec![];
        }
        a.iter().map(|e| self.mul(e, c)).collect()
    }

    fn power(&self, a: &Poly<Self>, n: usize) -> Poly<Self> {
        (0..n).fold(self.unit(), |p, _| self.poly_mul(&p, a))
    }

    fn product(&self, factors: &[&Poly<Self>]) -> Poly<Self> {
        factors
            .iter()
            .fold(self.unit(), |p, factor| self.poly_mul(&p, factor))
    }

    fn derivative(&self, a: &Poly<Self>) -> Poly<Self> {
        let degree = a.len().saturating_sub(1);
        let terms = a[..degree].iter().enumerate();
        // The characteristic is far above every degree.
        terms
            .map(|(i, c)| self.mul(c, &self.integer((degree - i) as i64)))
            .collect()
    }

    /// `a/b` in lowest terms.
    fn reduced(&self, a: &Poly<Self>, b: &Poly<Self>) -> Option<(Poly<Self>, Poly<Self>)> {
        if a.is_empty() {
            return Some((vec![], self.unit()));
        }
        let common = self.poly_gcd(a, b)?;
        if common.len() == 1 {
            return Some((a.clone(), b.clone()));
        }
        Some((self.poly_div(a, &common)?.0, self.poly_div(b, &common)?.0))
    }

    /// The solutions of `sum(v[i]*columns[i]) = 0`: one for each free unknown,
    /// which is 1 while the other free ones are 0.
    fn kernel(&self, columns: &[Vec<Self::Element>]) -> Option<Vec<Vec<Self::Element>>> {
        let height = columns.first().map_or(0, Vec::len);
        let mut rows: Vec<Vec<Self::Element>> = (0..height)
            .map(|i| columns.iter().map(|c| c[i].clone()).collect())
            .collect();
        let mut pivots = vec![];
        for column in 0..columns.len() {
            let done = pivots.len();
            let Some(found) = (done..height).find(|i| !self.is_zero(&rows[*i][column])) else {
                continue;
            };
            rows.swap(done, found);
            let pivot = rows[done][column].clone();
            for e in &mut rows[done] {
                *e = self.quotient(e, &pivot)?;
            }
            let row = rows[done].clone();
            for (i, other) in rows.iter_mut().enumerate() {
                if i == done || self.is_zero(&other[column]) {
                    continue;
                }
                let factor = other[column].clone();
                for (e, r) in other.iter_mut().zip(&row) {
                    *e = self.sub(e, &self.mul(&factor, r));
                }
            }
            pivots.push(column);
        }
        let free = (0..columns.len()).filter(|c| !pivots.contains(c));
        Some(
            free.map(|column| {
                let mut v = vec![self.integer(0); columns.len()];
                v[column] = self.integer(1);
                for (row, pivot) in rows.iter().zip(&pivots) {
                    v[*pivot] = self.sub(&self.integer(0), &row[column]);
                }
                v
            })
            .collect(),
        )
    }
}

/// The integers modulo [`PRIME`].
pub(crate) struct Modular;

pub(crate) const PRIME: u64 = (1 << 31) - 1;

impl Modular {
    fn stripped(mut p: Vec<u64>) -> Vec<u64> {
        let zeros = p.iter().take_while(|c| **c == 0).count();
        p.drain(..zeros);
        p
    }

    fn combined(a: &[u64], b: &[u64], f: impl Fn(u64, u64) -> u64) -> Vec<u64> {
        let n = a.len().max(b.len());
        let at = |p: &[u64], i: usize| (i + p.len()).checked_sub(n).map_or(0, |i| p[i]);
        Self::stripped((0..n).map(|i| f(at(a, i), at(b, i))).collect())
    }

    /// The value of an exact number.
    pub(crate) fn residue(n: &BigInt) -> u64 {
        let p = BigInt::from(PRIME);
        let r = ((n % &p) + &p) % &p;
        r.to_u64().expect("a residue")
    }

    pub(crate) fn power_of(mut a: u64, mut n: u64) -> u64 {
        let mut r = 1;
        while n > 0 {
            if n & 1 == 1 {
                r = r * a % PRIME;
            }
            a = a * a % PRIME;
            n >>= 1;
        }
        r
    }
}

impl Field for Modular {
    type Element = u64;

    fn integer(&self, n: i64) -> u64 {
        n.rem_euclid(PRIME as i64) as u64
    }
    fn is_zero(&self, a: &u64) -> bool {
        *a == 0
    }
    fn sub(&self, a: &u64, b: &u64) -> u64 {
        (a + PRIME - b) % PRIME
    }
    fn mul(&self, a: &u64, b: &u64) -> u64 {
        a * b % PRIME
    }
    fn quotient(&self, a: &u64, b: &u64) -> Option<u64> {
        (*b != 0).then(|| a * Self::power_of(*b, PRIME - 2) % PRIME)
    }
    fn poly_add(&self, a: &Vec<u64>, b: &Vec<u64>) -> Vec<u64> {
        Self::combined(a, b, |a, b| (a + b) % PRIME)
    }
    fn poly_sub(&self, a: &Vec<u64>, b: &Vec<u64>) -> Vec<u64> {
        Self::combined(a, b, |a, b| (a + PRIME - b) % PRIME)
    }
    fn poly_mul(&self, a: &Vec<u64>, b: &Vec<u64>) -> Vec<u64> {
        if a.is_empty() || b.is_empty() {
            return vec![];
        }
        let mut p = vec![0; a.len() + b.len() - 1];
        for (i, s) in a.iter().enumerate() {
            for (e, t) in p[i..].iter_mut().zip(b) {
                *e = (*e + s * t) % PRIME;
            }
        }
        p
    }
    fn poly_div(&self, a: &Vec<u64>, b: &Vec<u64>) -> Option<(Vec<u64>, Vec<u64>)> {
        let inverse = self.quotient(&1, b.first()?)?;
        let Some(steps) = (a.len() + 1).checked_sub(b.len()) else {
            return Some((vec![], a.clone()));
        };
        let (mut quotient, mut rest) = (Vec::with_capacity(steps), a.clone());
        for i in 0..steps {
            let q = rest[i] * inverse % PRIME;
            quotient.push(q);
            if q != 0 {
                for (e, c) in rest[i..].iter_mut().zip(b) {
                    *e = (*e + (PRIME - q) * c) % PRIME;
                }
            }
        }
        rest.drain(..steps);
        Some((Self::stripped(quotient), Self::stripped(rest)))
    }
    fn poly_gcd(&self, a: &Vec<u64>, b: &Vec<u64>) -> Option<Vec<u64>> {
        let (mut a, mut b) = (a.clone(), b.clone());
        while !b.is_empty() {
            let rest = self.poly_div(&a, &b)?.1;
            a = std::mem::replace(&mut b, rest);
        }
        let inverse = self.quotient(&1, a.first()?)?;
        Some(self.scaled(&a, &inverse))
    }
}

/// The rational numbers, or the rational functions of the parameters.
impl Field for Dom {
    type Element = Coef;

    fn integer(&self, n: i64) -> Coef {
        self.from_int(n)
    }
    fn is_zero(&self, a: &Coef) -> bool {
        a.is_zero()
    }
    fn sub(&self, a: &Coef, b: &Coef) -> Coef {
        Dom::sub(self, a, b)
    }
    fn mul(&self, a: &Coef, b: &Coef) -> Coef {
        Dom::mul(self, a, b)
    }
    fn quotient(&self, a: &Coef, b: &Coef) -> Option<Coef> {
        if b.is_zero() || bela_par::work::stop() {
            return None;
        }
        self.exquo(a, b).ok()
    }
    fn poly_add(&self, a: &Vec<Coef>, b: &Vec<Coef>) -> Vec<Coef> {
        dup_add(a, b, self)
    }
    fn poly_sub(&self, a: &Vec<Coef>, b: &Vec<Coef>) -> Vec<Coef> {
        dup_sub(a, b, self)
    }
    fn poly_mul(&self, a: &Vec<Coef>, b: &Vec<Coef>) -> Vec<Coef> {
        dup_mul(a, b, self)
    }
    fn poly_div(&self, a: &Vec<Coef>, b: &Vec<Coef>) -> Option<(Vec<Coef>, Vec<Coef>)> {
        if b.is_empty() || bela_par::work::stop() {
            return None;
        }
        dup_div(a, b, self).ok()
    }
    fn poly_gcd(&self, a: &Vec<Coef>, b: &Vec<Coef>) -> Option<Vec<Coef>> {
        if bela_par::work::stop() {
            return None;
        }
        dup_gcd(a, b, self).ok()
    }
}
