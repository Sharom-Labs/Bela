//! Low-to-high exact division: cancel one quotient limb using the inverse
//! of an odd divisor modulo 2^64, rather than repeatedly dividing u128/u64.
//! Only used where the Gram-determinant identities guarantee divisibility.

use num_bigint::BigInt;
use num_traits::Zero as _;

pub(super) fn divide(a: BigInt, b: &BigInt) -> BigInt {
    Divisor::new(b).divide(a)
}

/// A swap updates several Gram projections with the same pair of divisors.
/// Prepare the odd limbs and the low-limb inverse only once per divisor.
pub(super) struct Divisor<'a> {
    value: &'a BigInt,
    prepared: std::cell::OnceCell<(usize, Vec<u64>, u64)>,
}

impl<'a> Divisor<'a> {
    pub(super) fn new(value: &'a BigInt) -> Self {
        Self {
            value,
            prepared: std::cell::OnceCell::new(),
        }
    }

    pub(super) fn divide(&self, a: BigInt) -> BigInt {
        let b = self.value;
        #[cfg(test)]
        let _stage = bela_polys::factor_profile::span("lll.exact_div");
        #[cfg(test)]
        if bela_polys::factor_profile::reference_division() {
            return num_integer::Integer::div_rem(&a, b).0;
        }
        if a.bits() < 256 || b.bits() < 128 {
            let (q, r) = num_integer::Integer::div_rem(&a, b);
            debug_assert!(r.is_zero(), "integral Gram-determinant identity");
            return q;
        }
        let (shift, divisor, inverse) = self.prepared.get_or_init(|| {
            let shift = b.trailing_zeros().expect("nonzero divisor") as usize;
            let divisor = (b.magnitude() >> shift).to_u64_digits();
            let mut inverse = 1u64;
            for _ in 0..6 {
                inverse = inverse.wrapping_mul(2u64.wrapping_sub(divisor[0].wrapping_mul(inverse)));
            }
            (shift, divisor, inverse)
        });
        debug_assert!(a.trailing_zeros().is_some_and(|n| n >= *shift as u64));
        let mut digits = a.magnitude().iter_u64_digits().skip(*shift / 64);
        let offset = *shift % 64;
        let mut numerator: Vec<u64> = if offset == 0 {
            digits.collect()
        } else {
            // Drop the low bits while copying the limbs into the division buffer,
            // without materializing a second BigUint.
            let mut out = Vec::with_capacity(digits.len());
            if let Some(mut word) = digits.next() {
                for high in digits {
                    out.push((word >> offset) | (high << (64 - offset)));
                    word = high;
                }
                let high = word >> offset;
                if high != 0 {
                    out.push(high);
                }
            }
            out
        };
        let len = numerator.len() - divisor.len() + 1;
        let mut quotient = Vec::with_capacity(2 * len);
        for i in 0..len {
            let digit = numerator[i].wrapping_mul(*inverse);
            let mut carry = 0u128;
            for (j, &d) in divisor.iter().enumerate() {
                let product = u128::from(digit) * u128::from(d) + carry;
                let (word, borrow) = numerator[i + j].overflowing_sub(product as u64);
                numerator[i + j] = word;
                carry = (product >> 64) + u128::from(borrow);
            }
            let mut j = i + divisor.len();
            while carry != 0 {
                let (word, borrow) = numerator[j].overflowing_sub(carry as u64);
                numerator[j] = word;
                carry = u128::from(borrow);
                j += 1;
            }
            quotient.push(digit as u32);
            quotient.push((digit >> 32) as u32);
        }
        // A partial low-limb quotient never exceeds the exact positive quotient,
        // so subtraction cannot borrow past the numerator. Every limb cancels.
        #[cfg(test)]
        assert!(numerator.iter().all(|&word| word == 0));
        BigInt::new(a.sign() * b.sign(), quotient)
    }
}

#[cfg(test)]
#[path = "exact/tests.rs"]
mod tests;
