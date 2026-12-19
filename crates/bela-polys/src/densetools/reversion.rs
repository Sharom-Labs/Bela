//! Reversion over caller coefficients, without eager domain conversion.
use crate::domain::{Dom, PolyError};
use num_bigint::BigInt;
use num_traits::{Signed, Zero};

pub fn supported(domain: &Dom) -> bool {
    matches!(domain, Dom::ZZ | Dom::QQ)
}

pub enum Precision {
    Integer(BigInt),
    Float(f64),
    NonNumber(String),
}

#[derive(Debug)]
pub enum RevertError<E> {
    Protocol(E),
    Algebra(PolyError),
}
impl<E> From<E> for RevertError<E> {
    fn from(error: E) -> Self {
        Self::Protocol(error)
    }
}

/// Ordinary scalar protocols, retaining the caller's coefficient kinds.
pub trait RevertHost {
    type Scalar: Clone;
    type Error;
    fn zero(&self) -> Self::Scalar;
    fn one(&self) -> Self::Scalar;
    fn two(&self) -> Self::Scalar;
    fn integer_one(&self) -> Self::Scalar;
    fn truth(&self, value: &Self::Scalar) -> Result<bool, Self::Error>;
    fn equal(&self, a: &Self::Scalar, b: &Self::Scalar) -> Result<bool, Self::Error>;
    fn neg(&self, a: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    fn add(&self, a: &Self::Scalar, b: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    fn sub(&self, a: &Self::Scalar, b: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    fn mul(&self, a: &Self::Scalar, b: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    fn div(&self, a: &Self::Scalar, b: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    fn floor_div(&self, a: &Self::Scalar, b: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    fn remainder(&self, a: &Self::Scalar, b: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
    fn square(&self, a: &Self::Scalar) -> Result<Self::Scalar, Self::Error>;
}

pub fn invert<H: RevertHost>(
    h: &H,
    a: &H::Scalar,
    field: bool,
) -> Result<H::Scalar, RevertError<H::Error>> {
    if field {
        if h.truth(a)? {
            return Ok(h.div(&h.integer_one(), a)?);
        }
    } else if h.equal(a, &h.one())? || h.equal(&h.neg(a)?, &h.one())? {
        return Ok(a.clone());
    }
    Err(RevertError::Algebra(PolyError::NotReversible))
}

fn steps<E>(precision: Precision) -> Result<usize, RevertError<E>> {
    let log = match precision {
        Precision::Integer(n) if !n.is_negative() && !n.is_zero() => crate::primes::log2_big(&n),
        Precision::Float(n) if n > 0.0 => n.log2(),
        Precision::NonNumber(name) => {
            return Err(RevertError::Algebra(PolyError::Type(format!(
                "must be real number, not {name}"
            ))));
        }
        Precision::Float(n) if n.is_nan() => {
            return Err(RevertError::Algebra(PolyError::Value(
                "cannot convert float NaN to integer".into(),
            )));
        }
        _ => {
            return Err(RevertError::Algebra(PolyError::Value(
                "expected a positive input".into(),
            )));
        }
    };
    if !log.is_finite() {
        return Err(RevertError::Algebra(PolyError::Overflow(
            "cannot convert float infinity to integer".into(),
        )));
    }
    Ok(log.ceil().max(0.0) as usize)
}

fn strip<H: RevertHost>(h: &H, mut f: Vec<H::Scalar>) -> Result<Vec<H::Scalar>, H::Error> {
    let mut first = 0;
    while first < f.len() && !h.truth(&f[first])? {
        first += 1;
    }
    f.drain(..first);
    Ok(f)
}
fn square<H: RevertHost>(h: &H, f: &[H::Scalar]) -> Result<Vec<H::Scalar>, H::Error> {
    if f.is_empty() {
        return Ok(vec![]);
    }
    let degree = f.len() - 1;
    let mut out = vec![];
    for i in 0..=2 * degree {
        let lo = i.saturating_sub(degree);
        let count = i.min(degree) - lo + 1;
        let mut c = h.zero();
        for j in lo..lo + count / 2 {
            c = h.add(&c, &h.mul(&f[j], &f[i - j])?)?;
        }
        c = h.add(&c, &c)?;
        if count % 2 == 1 {
            c = h.add(&c, &h.square(&f[lo + count / 2])?)?;
        }
        out.push(c);
    }
    strip(h, out)
}
fn multiply<H: RevertHost>(
    h: &H,
    f: &[H::Scalar],
    g: &[H::Scalar],
) -> Result<Vec<H::Scalar>, H::Error> {
    if f.len() == g.len() {
        let mut same = true;
        for (a, b) in f.iter().zip(g) {
            if !h.equal(a, b)? {
                same = false;
                break;
            }
        }
        if same {
            return square(h, f);
        }
    }
    if f.is_empty() || g.is_empty() {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for i in 0..f.len() + g.len() - 1 {
        let mut c = h.zero();
        for j in i.saturating_sub(g.len() - 1)..=i.min(f.len() - 1) {
            c = h.add(&c, &h.mul(&f[j], &g[i - j])?)?;
        }
        out.push(c);
    }
    strip(h, out)
}
fn subtract<H: RevertHost>(
    h: &H,
    f: &[H::Scalar],
    g: &[H::Scalar],
) -> Result<Vec<H::Scalar>, H::Error> {
    if g.is_empty() {
        return Ok(f.to_vec());
    }
    if f.is_empty() {
        return g.iter().map(|x| h.neg(x)).collect();
    }
    let mut out = vec![];
    let common = f.len().min(g.len());
    if f.len() > g.len() {
        out.extend_from_slice(&f[..f.len() - common]);
    } else {
        for x in &g[..g.len() - common] {
            out.push(h.neg(x)?);
        }
    }
    for (a, b) in f[f.len() - common..].iter().zip(&g[g.len() - common..]) {
        out.push(h.sub(a, b)?);
    }
    if f.len() == g.len() {
        strip(h, out)
    } else {
        Ok(out)
    }
}

/// Newton iteration in raw coefficients. Inversion precedes precision parsing;
/// precision one returns without touching any other coefficient. Reduction
/// uses the actual monic x-power divisor operations, retaining scalar kinds.
pub fn revert<H: RevertHost>(
    h: &H,
    constant: impl FnOnce() -> Result<H::Scalar, H::Error>,
    mut coefficients: impl FnMut() -> Result<Vec<H::Scalar>, H::Error>,
    field: bool,
    precision: impl FnOnce() -> Result<Precision, H::Error>,
) -> Result<Vec<H::Scalar>, RevertError<H::Error>> {
    let constant = constant()?;
    let mut g = vec![invert(h, &constant, field)?];
    let mut divisor = vec![h.one(), h.zero(), h.zero()];
    let iterations = steps(precision()?)?;
    for _ in 0..iterations {
        let a = g
            .iter()
            .map(|c| h.mul(c, &h.two()))
            .collect::<Result<Vec<_>, _>>()?;
        let f = coefficients()?;
        let b = multiply(h, &f, &square(h, &g)?)?;
        let mut r = subtract(h, &a, &b)?;
        while r.len() >= divisor.len() {
            if !field && h.truth(&h.remainder(&r[0], &divisor[0])?)? {
                break;
            }
            let leading = if field {
                h.div(&r[0], &divisor[0])?
            } else {
                h.floor_div(&r[0], &divisor[0])?
            };
            let shift = r.len() - divisor.len();
            let mut product = divisor
                .iter()
                .map(|v| h.mul(v, &leading))
                .collect::<Result<Vec<_>, _>>()?;
            product.extend((0..shift).map(|_| h.zero()));
            let reduced = subtract(h, &r, &product)?;
            if reduced.len() >= r.len() {
                return Err(RevertError::Algebra(PolyError::PolynomialDivisionFailed));
            }
            r = reduced;
        }
        g = r;
        let shift = divisor.len() - 1;
        divisor
            .try_reserve(shift)
            .map_err(|_| RevertError::Algebra(PolyError::Memory))?;
        divisor.extend((0..shift).map(|_| h.zero()));
    }
    Ok(g)
}

#[cfg(test)]
#[path = "reversion/raw_reversion_tests.rs"]
mod raw_reversion_tests;
