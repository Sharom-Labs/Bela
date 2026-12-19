//! Exact decimal nearest/ties-even rounding; never use f64 formatting to certify.
use crate::{Decimal, Failure, Result};
use bela_ball::{Ball, Dyadic, Int, MAX_BITS};

fn pow10(exponent: u64) -> Result<Int> {
    if exponent > 200_000 {
        return Err(Failure::DecimalBudget);
    }
    Ok(Int::from(10).pow(exponent as u32))
}
fn times(a: Int, b: Int) -> Result<Int> {
    if a.bits() + b.bits() > MAX_BITS {
        return Err(Failure::DecimalBudget);
    }
    Ok(a * b)
}
fn fraction(x: &Dyadic) -> Result<(Int, Int)> {
    let c = x.coefficient();
    let negative = c < &Int::from(0);
    let c = if negative { -c } else { c.clone() };
    let e = x.exponent();
    let count = e.unsigned_abs();
    if count > MAX_BITS || c.bits() + count > MAX_BITS {
        return Err(Failure::DecimalBudget);
    }
    Ok(if e >= 0 {
        (c << count as usize, Int::from(1))
    } else {
        (c, Int::from(1) << count as usize)
    })
}

pub(crate) fn round(x: &Dyadic, digits: u32) -> Result<Decimal> {
    let (n, d) = fraction(x)?;
    if n == Int::from(0) {
        return Err(Failure::ZeroNotExcluded);
    }
    let mut binade = n.to_string().len() as i64 - d.to_string().len() as i64;
    let at_least = if binade >= 0 {
        n >= times(d.clone(), pow10(binade as u64)?)?
    } else {
        times(n.clone(), pow10(binade.unsigned_abs())?)? >= d
    };
    if !at_least {
        binade -= 1;
    }
    let mut exponent = binade - i64::from(digits) + 1;
    let (n, d) = if exponent >= 0 {
        (n, times(d, pow10(exponent as u64)?)?)
    } else {
        (times(n, pow10(exponent.unsigned_abs())?)?, d)
    };
    let mut q = &n / &d;
    let twice_remainder = (&n % &d) * 2;
    if twice_remainder > d || twice_remainder == d && &q % 2 != Int::from(0) {
        q += 1;
    }
    if q.to_string().len() > digits as usize {
        q /= 10;
        exponent += 1;
    }
    if x.coefficient() < &Int::from(0) {
        q = -q;
    }
    Ok(Decimal {
        significand: q,
        exponent,
        digits,
    })
}
pub(crate) fn certify(ball: &Ball, digits: u32) -> Result<Decimal> {
    let (lo, hi) = ball.bounds()?;
    let a = round(&lo, digits)?;
    let b = round(&hi, digits)?;
    if a == b {
        Ok(a)
    } else {
        Err(Failure::RoundingDisagreement)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn halfway_even_sign_and_decade_carry() {
        for (value, digits, mantissa, exponent) in [
            (125, 2, 12, 1),
            (135, 2, 14, 1),
            (-125, 2, -12, 1),
            (-135, 2, -14, 1),
            (995, 2, 10, 2),
        ] {
            let got = round(&Dyadic::integer(value).unwrap(), digits).unwrap();
            assert_eq!(got.significand, Int::from(mantissa));
            assert_eq!(got.exponent, exponent);
        }
    }
}
