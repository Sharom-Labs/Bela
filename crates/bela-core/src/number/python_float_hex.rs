//! CPython-compatible hexadecimal float parsing, without decimal conversion.
use crate::{Error, Result};
use num_bigint::BigUint;
use num_integer::Integer as _;
use num_traits::{ToPrimitive as _, Zero as _};
fn invalid() -> Error {
    Error::InvalidArgument("invalid hexadecimal floating-point string".into())
}
fn overflow() -> Error {
    Error::Overflow("hexadecimal value too large to represent as a float".into())
}
fn space(c: char) -> bool {
    c == ' ' || matches!(c, '\t'..='\r')
}
fn digit(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

pub fn fromhex(text: &str) -> Result<f64> {
    let text = text.trim_matches(space);
    let (negative, text) = if let Some(s) = text.strip_prefix('-') {
        (true, s)
    } else {
        (false, text.strip_prefix('+').unwrap_or(text))
    };
    let sign = if negative { 1u64 << 63 } else { 0 };
    if text.eq_ignore_ascii_case("inf") || text.eq_ignore_ascii_case("infinity") {
        return Ok(f64::from_bits(sign | f64::INFINITY.to_bits()));
    }
    if text.eq_ignore_ascii_case("nan") {
        return Ok(f64::from_bits(sign | f64::NAN.to_bits()));
    }
    let bytes = text.as_bytes();
    let mut i = if bytes.starts_with(b"0x") || bytes.starts_with(b"0X") {
        2
    } else {
        0
    };
    let start = i;
    while i < bytes.len() && digit(bytes[i]) {
        i += 1;
    }
    let integer_end = i;
    let fraction_start = if bytes.get(i) == Some(&b'.') {
        i += 1;
        i
    } else {
        i
    };
    while i < bytes.len() && digit(bytes[i]) {
        i += 1;
    }
    let fraction_end = i;
    if integer_end == start && fraction_end == fraction_start {
        return Err(invalid());
    }
    let mut exponent = 0i128;
    if matches!(bytes.get(i), Some(b'p' | b'P')) {
        i += 1;
        let exp_negative = bytes.get(i) == Some(&b'-');
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exp_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            exponent = exponent
                .saturating_mul(10)
                .saturating_add(i128::from(bytes[i] - b'0'))
                .min(i128::MAX / 4);
            i += 1;
        }
        if i == exp_start {
            return Err(invalid());
        }
        if exp_negative {
            exponent = -exponent;
        }
    }
    if i != bytes.len() {
        return Err(invalid());
    }
    let mut digits = Vec::with_capacity(integer_end - start + fraction_end - fraction_start);
    digits.extend_from_slice(&bytes[start..integer_end]);
    digits.extend_from_slice(&bytes[fraction_start..fraction_end]);
    let mantissa = BigUint::parse_bytes(&digits, 16).ok_or_else(invalid)?;
    if mantissa.is_zero() {
        return Ok(f64::from_bits(sign));
    }
    exponent -= 4 * (fraction_end - fraction_start) as i128;
    let top = i128::from(mantissa.bits()) - 1 + exponent;
    if top > 1023 {
        return Err(overflow());
    }
    if top < -1075 {
        return Ok(f64::from_bits(sign));
    }
    let mut unit = (top - 52).max(-1074);
    let shift = exponent - unit;
    let mut rounded = if shift >= 0 {
        &mantissa << (shift as usize)
    } else {
        let drop = (-shift) as u64;
        let mut q = &mantissa >> (drop as usize);
        if mantissa.bit(drop - 1)
            && (mantissa.trailing_zeros().expect("nonzero") < drop - 1 || q.is_odd())
        {
            q += 1u32;
        }
        q
    }
    .to_u64()
    .expect("rounded IEEE significand fits u64");
    if rounded == 1u64 << 53 {
        rounded >>= 1;
        unit += 1;
    }
    let bits = if rounded < 1u64 << 52 {
        rounded
    } else {
        let biased = unit + 52 + 1023;
        if biased >= 2047 {
            return Err(overflow());
        }
        ((biased as u64) << 52) | (rounded - (1u64 << 52))
    };
    Ok(f64::from_bits(sign | bits))
}

#[cfg(test)]
#[path = "python_float_hex/tests.rs"]
mod tests;
