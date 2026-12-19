//! Hensel lifting with the source precision's ordinary scalar arithmetic.
use super::{Dup, hensel_split};
pub use crate::densetools::integer_source::HenselHost;
use crate::densetools::reversion::Precision;
use crate::domain::{Coef, Dom, PolyError};
use num_traits::{Signed as _, ToPrimitive as _, Zero as _};

#[derive(Debug)]
pub enum LiftError<E> {
    Protocol(E),
    Algebra(PolyError),
}
impl<E> From<E> for LiftError<E> {
    fn from(error: E) -> Self {
        Self::Protocol(error)
    }
}

fn iterations(precision: Precision) -> Result<usize, PolyError> {
    let logarithm = match precision {
        Precision::Integer(n) => {
            if n.is_zero() || n.is_negative() {
                return Err(PolyError::Value("expected a positive input".into()));
            }
            // math.log2 accepts huge integers, but still returns a rounded
            // float (a value just above a power of two can round down).
            if let Some(value) = n.to_f64().filter(|value| value.is_finite()) {
                value.log2().ceil()
            } else {
                let shift = n.bits().saturating_sub(53);
                let leading = (&n >> shift).to_f64().expect("53-bit mantissa");
                (leading.log2() + shift as f64).ceil()
            }
        }
        Precision::Float(n) => {
            if n <= 0.0 {
                return Err(PolyError::Value("expected a positive input".into()));
            }
            n.log2().ceil()
        }
        Precision::NonNumber(name) => {
            return Err(PolyError::Type(format!("must be real number, not {name}")));
        }
    };
    if logarithm.is_nan() {
        return Err(PolyError::Value(
            "cannot convert float NaN to integer".into(),
        ));
    }
    if logarithm.is_infinite() {
        return Err(PolyError::Overflow(
            "cannot convert float infinity to integer".into(),
        ));
    }
    // A positive precision below one has a non-positive iteration count:
    // Python's range(1, d + 1) then executes no steps.
    Ok(logarithm.max(0.0) as usize)
}

/// ZZ.gcdex calls igcdex, which truncates both arguments with builtin int
/// before computing its Bezout coefficients. The original modulus is still
/// used by the caller's subsequent polynomial truncation.
fn bezout<H: HenselHost>(h: &H, mut a: H::Scalar, mut b: H::Scalar) -> Result<H::Scalar, H::Error> {
    a = h.integer(&a)?;
    b = h.integer(&b)?;
    if !h.truth(&a)? || !h.truth(&b)? {
        let mut g = if h.truth(&a)? { a.clone() } else { b.clone() };
        if h.less(&g, &h.zero())? {
            g = h.neg(&g)?;
        }
        return if h.truth(&g)? {
            h.floor_div(&a, &g)
        } else {
            Ok(h.zero())
        };
    }
    let negative_a = h.less(&a, &h.zero())?;
    if negative_a {
        a = h.neg(&a)?;
    }
    if h.less(&b, &h.zero())? {
        b = h.neg(&b)?;
    }
    let (mut x, mut r) = (h.one(), h.zero());
    while h.truth(&b)? {
        let q = h.floor_div(&a, &b)?;
        let c = h.remainder(&a, &b)?;
        a = b;
        b = c;
        let next = h.sub(&x, &h.mul(&q, &r)?)?;
        x = r;
        r = next;
    }
    if negative_a { h.neg(&x) } else { Ok(x) }
}

pub fn lift<H: HenselHost>(
    h: &H,
    p: u64,
    source_prime: &H::Scalar,
    f: &[Coef],
    factors: &[Dup],
    precision: &H::Scalar,
) -> Result<Vec<Vec<H::Scalar>>, LiftError<H::Error>> {
    if factors.len() == 1 {
        let modulus = h.power(source_prime, precision)?;
        let lc = f.first().cloned().unwrap_or_else(|| Dom::ZZ.zero());
        let s = bezout(h, h.coefficient(&lc), modulus.clone())?;
        // dup_mul_ground returns the empty polynomial immediately for a
        // zero multiplier, before truncation can attempt modulo zero.
        if !h.truth(&s)? || f.is_empty() {
            return Ok(vec![vec![]]);
        }
        let mut out = Vec::with_capacity(f.len());
        for coefficient in f {
            let c = h.mul(&h.coefficient(coefficient), &s)?;
            let c = h.remainder(&c, &modulus)?;
            let half = h.floor_div(&modulus, &h.two())?;
            out.push(if h.less(&half, &c)? {
                h.sub(&c, &modulus)?
            } else {
                c
            });
        }
        let mut first = 0;
        while first < out.len() && !h.truth(&out[first])? {
            first += 1;
        }
        return Ok(vec![out.into_iter().skip(first).collect()]);
    }
    let projected = h.precision(precision)?;
    if let Precision::Float(value) = &projected
        && *value <= 0.0
    {
        return Err(LiftError::Algebra(PolyError::Value(format!(
            "expected a positive input, got {}",
            h.float_repr(*value)?
        ))));
    }
    let steps = iterations(projected).map_err(LiftError::Algebra)?;
    if factors.is_empty() {
        return Err(LiftError::Algebra(PolyError::Other(
            "IndexError: list index out of range".into(),
        )));
    }
    // The source entry preserves every correction, including any failure
    // from the final Bezout step on caller-provided factors.
    let (g, g2) = hensel_split(p, f, factors, steps, false).map_err(LiftError::Algebra)?;
    let mid = factors.len() / 2;
    let mut out = lift(h, p, source_prime, &g, &factors[..mid], precision)?;
    out.extend(lift(h, p, source_prime, &g2, &factors[mid..], precision)?);
    Ok(out)
}

#[cfg(test)]
#[path = "hensel_source/tests.rs"]
mod tests;
