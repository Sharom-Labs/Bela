//! Integer arithmetic used by polynomial domains.

use num_bigint::{BigInt, Sign};
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

pub use bela_polys_support::intgcd::{gcd, gcd_uint, lcm};

/// A floor remainder for a word-sized magnitude, without allocating a
/// BigInt modulus or remainder. `p` must be nonzero; wider magnitudes decline.
pub(crate) fn word_mod_floor(n: &BigInt, p: u64) -> Option<u64> {
    let magnitude = n.magnitude().to_u64()?;
    let remainder = magnitude % p;
    Some(if n.sign() == Sign::Minus && remainder != 0 {
        p - remainder
    } else {
        remainder
    })
}

/// The exact integer quotient, or None for a nonzero remainder. The caller
/// checks zero denominators so each domain can retain its own error policy.
pub(crate) fn exact_quotient(numerator: &BigInt, denominator: &BigInt) -> Option<BigInt> {
    if denominator.magnitude().is_one() {
        return Some(if denominator.sign() == Sign::Minus {
            -numerator
        } else {
            numerator.clone()
        });
    }
    let (quotient, remainder) = numerator.div_rem(denominator);
    remainder.is_zero().then_some(quotient)
}
