//! Gray codes (SymPy's `graycode`): conversions between binary and
//! reflected Gray code strings, unranking, and the step from one code to
//! the next used by `GrayCode.generate_gray`.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use crate::{Error, Result};

fn digit(c: char) -> Result<u32> {
    c.to_digit(10)
        .ok_or_else(|| Error::value(format!("invalid literal for int() with base 10: '{c}'")))
}

fn first(s: &str) -> Result<char> {
    s.chars().next().ok_or_else(|| Error {
        kind: crate::ErrorKind::Index,
        message: "string index out of range".into(),
    })
}

/// `gray_to_bin(bin_list)`.
pub fn gray_to_bin(s: &str) -> Result<String> {
    let mut b = vec![first(s)?];
    for (i, c) in s.chars().enumerate().skip(1) {
        b.push(if b[i - 1] != c { '1' } else { '0' });
    }
    Ok(b.into_iter().collect())
}

/// `bin_to_gray(bin_list)`.
pub fn bin_to_gray(s: &str) -> Result<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut b = vec![first(s)?];
    for i in 1..chars.len() {
        let v = digit(chars[i])? ^ digit(chars[i - 1])?;
        b.push(if v == 1 { '1' } else { '0' });
    }
    Ok(b.into_iter().collect())
}

/// `GrayCode.unrank(n, rank)`: the code of rank `rank` on `n` bits.
pub fn unrank(n: usize, rank: &BigInt) -> String {
    let mut out = String::with_capacity(n);
    let mut k = rank.clone();
    for bits in (1..=n).rev() {
        if bits == 1 {
            out.push(if k.mod_floor(&BigInt::from(2)).is_zero() {
                '0'
            } else {
                '1'
            });
            break;
        }
        let m = BigInt::one() << (bits - 1);
        if k < m {
            out.push('0');
        } else {
            out.push('1');
            k = &m - k.mod_floor(&m) - 1;
        }
    }
    out
}

/// `int(s, 2)` of a string of binary digits.
pub fn parse_bin(s: &str) -> Result<BigInt> {
    BigInt::parse_bytes(s.as_bytes(), 2)
        .ok_or_else(|| Error::value(format!("invalid literal for int() with base 2: '{s}'")))
}

/// `bin(v)[2:].rjust(n, '0')` (for `v >= 0`).
pub fn to_bin(v: &BigInt, n: usize) -> String {
    let s = if v.is_zero() {
        "0".to_string()
    } else {
        v.to_str_radix(2)
    };
    format!("{s:0>n$}")
}

/// The rank of a code: `int(gray_to_bin(code), 2)`.
pub fn rank(code: &str) -> Result<BigInt> {
    parse_bin(&gray_to_bin(code)?)
}

/// The step of `generate_gray` after the code at position `i`: the code
/// value XOR the Gray code of the changed bits.
pub fn step(current: &BigInt, i: &BigInt) -> BigInt {
    let bbtc = i ^ (i + 1u32);
    let gbtc = &bbtc ^ (&bbtc >> 1u32);
    current ^ gbtc
}

/// `random_bitstring(n)` from `choice('01')` draws (`randbelow(2)` each).
pub fn random_bitstring(n: usize, rng: &mut dyn crate::Rand) -> Result<String> {
    (0..n)
        .map(|_| Ok(if rng.below(2)? == 0 { '0' } else { '1' }))
        .collect()
}

/// The number of bits as a `usize` (for a `BigInt` dimension).
pub fn bits(n: &BigInt) -> Option<usize> {
    n.to_usize()
}
