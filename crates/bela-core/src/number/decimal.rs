//! Decimal literals and conversions to exact numbers or precision-bounded floats.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed, ToPrimitive, Zero};
use bela_mp::{Mpf, Rnd, mpf};

use crate::{Error, Result};

/// Preserve integer-width precision inference for ordinary literals, without
/// interpreting a huge scientific scale as a request for billions of bits.
const MAX_IMPLICIT_SCALE: i64 = 10_000;
/// Resource limit for newly materialized exact decimal scales (about 416 KiB
/// of magnitude before arithmetic overhead). Float conversion does not use it.
const MAX_EXACT_SCALE: u32 = 1_000_000;

struct Decimal {
    mantissa: BigInt,
    scale: BigInt,
    digits: i64,
    trailing_zeros: usize,
    has_point: bool,
}

impl Decimal {
    fn parse(s: &str) -> Option<Self> {
        let (mantissa, exponent) = match s.split_once(['e', 'E']) {
            Some((m, e)) => {
                let digits = e.strip_prefix(['+', '-']).unwrap_or(e);
                if digits.is_empty() || !digits.bytes().all(|d| d.is_ascii_digit()) {
                    return None;
                }
                (m, e.parse::<BigInt>().ok()?)
            }
            None => (s, BigInt::ZERO),
        };
        let negative = mantissa.starts_with('-');
        let mantissa = mantissa.strip_prefix(['-', '+']).unwrap_or(mantissa);
        let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let mut digits = String::with_capacity(int.len() + frac.len());
        digits.push_str(int);
        digits.push_str(frac);
        if digits.is_empty() || !digits.bytes().all(|d| d.is_ascii_digit()) {
            return None;
        }
        let significant = digits.trim_start_matches('0');
        let trailing_zeros = significant.len() - significant.trim_end_matches('0').len();
        let count = i64::try_from(significant.len().max(1)).ok()?;
        let mantissa = digits.parse::<BigInt>().ok()?;
        Some(Self {
            mantissa: if negative { -mantissa } else { mantissa },
            scale: exponent - frac.len(),
            digits: count,
            trailing_zeros,
            has_point: s.split(['e', 'E']).next()?.contains('.'),
        })
    }

    fn precision(&self, automatic: bool) -> i64 {
        let mut digits = self.digits;
        if !self.has_point
            && !self.mantissa.is_zero()
            && let Some(scale) = self.scale.to_i64()
            && (0..=MAX_IMPLICIT_SCALE).contains(&scale)
        {
            digits += scale;
        }
        mpf::dps_to_prec(if automatic { digits } else { digits.max(15) })
    }

    fn exact(self) -> Result<(BigInt, BigInt)> {
        let one = BigInt::from(1u32);
        if self.mantissa.is_zero() {
            return Ok((BigInt::ZERO, one));
        }
        // Cancel decimal zeros before applying the allocation budget.
        let cancel = if self.scale.is_negative() {
            self.scale
                .magnitude()
                .to_usize()
                .unwrap_or(usize::MAX)
                .min(self.trailing_zeros)
        } else {
            0
        };
        let scale = self.scale + cancel;
        let magnitude = scale
            .magnitude()
            .to_u32()
            .filter(|&s| s <= MAX_EXACT_SCALE)
            .ok_or_else(|| {
                Error::Overflow(
                    "exact decimal rational is too large; use a Float with explicit precision"
                        .into(),
                )
            })?;
        let ten = BigInt::from(10u32);
        let n = if cancel == 0 {
            self.mantissa
        } else {
            self.mantissa / num_traits::pow(ten.clone(), cancel)
        };
        let power = ten.pow(magnitude);
        Ok(if scale.is_negative() {
            reduced(n, power)
        } else {
            (n * power, one)
        })
    }
}

/// Read a finite ASCII decimal as a float, inferring precision the same way
/// for all adapters. No exact rational is built just to infer the precision.
pub fn infer_decimal_float(s: &str, automatic: bool) -> Result<Option<(Mpf, i64)>> {
    let text = s.replace('_', "");
    let Some(d) = Decimal::parse(&text) else {
        return Ok(None);
    };
    let prec = d.precision(automatic);
    let value = mpf::from_decimal_parts(d.mantissa, d.scale, prec, Rnd::Nearest)
        .map_err(|_| Error::Overflow("decimal Float precision is too large".into()))?;
    Ok(Some((value, prec)))
}

/// Read a finite ASCII decimal or a quotient of two decimals exactly.
/// `None` leaves other syntax (or a zero divisor) to the caller.
pub fn exact_decimal_ratio(s: &str) -> Result<Option<(BigInt, BigInt)>> {
    let bytes = s.as_bytes();
    if bytes.iter().enumerate().any(|(i, &b)| {
        b == b'_'
            && !(i > 0
                && bytes[i - 1].is_ascii_digit()
                && bytes.get(i + 1).is_some_and(u8::is_ascii_digit))
    }) {
        return Ok(None);
    }
    let text = s.replace('_', "");
    let Some((left, right)) = text.split_once('/') else {
        return Decimal::parse(&text).map(Decimal::exact).transpose();
    };
    let (Some(mut numerator), Some(denominator)) = (Decimal::parse(left), Decimal::parse(right))
    else {
        return Ok(None);
    };
    if denominator.mantissa.is_zero() {
        return Ok(None);
    }
    // Cancel the scales before materializing either side.
    numerator.scale -= denominator.scale;
    let (p, q) = numerator.exact()?;
    Ok(Some(reduced(p, q * denominator.mantissa)))
}

/// The largest exponent read here; longer ones are left to the caller.
const MAX_EXP: i64 = 10_000;

/// `Fraction(s)` for a plain ASCII decimal: an optional sign, digits with
/// an optional fractional part (at least one digit in all) and an optional
/// `e`/`E` exponent, as `(numerator, denominator)` in lowest terms with a
/// positive denominator. None for anything else (underscores, whitespace,
/// non-ASCII digits, a `/`, an exponent beyond ±10000), which `Fraction`
/// may still accept.
pub fn decimal_fraction(s: &str) -> Option<(BigInt, BigInt)> {
    let b = s.as_bytes();
    let mut i = 0;
    let negative = match b.first() {
        Some(b'-') => {
            i = 1;
            true
        }
        Some(b'+') => {
            i = 1;
            false
        }
        _ => false,
    };
    let digits = |from: usize| from + b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let int_end = digits(i);
    let int_part = &s[i..int_end];
    let mut j = int_end;
    let mut frac_part = "";
    if b.get(j) == Some(&b'.') {
        let frac_end = digits(j + 1);
        frac_part = &s[j + 1..frac_end];
        j = frac_end;
    }
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    let mut exp: i64 = 0;
    if matches!(b.get(j), Some(b'e' | b'E')) {
        let mut k = j + 1;
        let exp_negative = match b.get(k) {
            Some(b'-') => {
                k += 1;
                true
            }
            Some(b'+') => {
                k += 1;
                false
            }
            _ => false,
        };
        let end = digits(k);
        if end == k || end - k > 6 {
            return None;
        }
        exp = s[k..end].parse().ok()?;
        if exp_negative {
            exp = -exp;
        }
        j = end;
    }
    if j != b.len() {
        return None;
    }
    let exp = exp - i64::try_from(frac_part.len()).ok()?;
    if exp.abs() > MAX_EXP {
        return None;
    }
    // up to 18 digits scaled by up to 10^18: in machine words
    if int_part.len() + frac_part.len() <= 18 && exp.abs() <= 18 {
        let n = int_part
            .bytes()
            .chain(frac_part.bytes())
            .fold(0i128, |n, c| n * 10 + i128::from(c - b'0'));
        let n = if negative { -n } else { n };
        let scale = 10i128.pow(u32::try_from(exp.unsigned_abs()).ok()?);
        let (n, d) = if exp >= 0 { (n * scale, 1) } else { (n, scale) };
        return Some(reduced_small(n, d));
    }
    let mut digits = String::with_capacity(int_part.len() + frac_part.len());
    digits.push_str(int_part);
    digits.push_str(frac_part);
    let mut n: BigInt = digits.parse().ok()?;
    if negative {
        n = -n;
    }
    let ten = BigInt::from(10u32);
    let scale = num_traits::pow(ten, usize::try_from(exp.unsigned_abs()).ok()?);
    let (n, d) = if exp >= 0 {
        (n * scale, BigInt::from(1u32))
    } else {
        (n, scale)
    };
    Some(reduced(n, d))
}

/// `Fraction(f)`: the exact value of a finite float in lowest terms, None
/// for an infinity or NaN.
pub fn float_fraction(f: f64) -> Option<(BigInt, BigInt)> {
    if !f.is_finite() {
        return None;
    }
    if f == 0.0 {
        return Some((BigInt::zero(), BigInt::from(1u32)));
    }
    let bits = f.to_bits();
    let negative = bits >> 63 == 1;
    let biased = ((bits >> 52) & 0x7ff) as i64;
    let fraction = bits & ((1u64 << 52) - 1);
    // value = mantissa * 2^exp
    let (mut mantissa, mut exp) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | (1u64 << 52), biased - 1075)
    };
    let shift = i64::from(mantissa.trailing_zeros()).min((-exp).max(0));
    mantissa >>= shift;
    exp += shift;
    let mut n = BigInt::from(mantissa);
    if negative {
        n = -n;
    }
    Some(if exp >= 0 {
        (n << usize::try_from(exp).ok()?, BigInt::from(1u32))
    } else {
        (n, BigInt::from(1u32) << usize::try_from(-exp).ok()?)
    })
}

/// [`reduced`] of word-sized `n/d` (`d` nonzero, neither `i128::MIN`).
fn reduced_small(n: i128, d: i128) -> (BigInt, BigInt) {
    let g = n.unsigned_abs().gcd(&d.unsigned_abs()) as i128;
    let (n, d) = if g == 0 { (n, d) } else { (n / g, d / g) };
    let (n, d) = if d < 0 { (-n, -d) } else { (n, d) };
    (BigInt::from(n), BigInt::from(d))
}

/// `n/d` in lowest terms with a positive denominator (`d` nonzero).
pub fn reduced(n: BigInt, d: BigInt) -> (BigInt, BigInt) {
    use num_traits::ToPrimitive as _;
    if let (Some(a), Some(b)) = (n.to_i128(), d.to_i128())
        && a != i128::MIN
        && b != i128::MIN
    {
        return reduced_small(a, b);
    }
    let g = n.gcd(&d);
    let (mut n, mut d) = if g.is_zero() {
        (n, d)
    } else {
        (n / &g, d / &g)
    };
    if d.is_negative() {
        n = -n;
        d = -d;
    }
    (n, d)
}

#[cfg(test)]
#[path = "decimal/tests.rs"]
mod tests;
