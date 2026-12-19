use super::*;
use num_bigint::{BigInt, Sign};

fn canonical_equal(actual: BigRational, expected: BigRational) {
    assert_eq!(actual.numer(), expected.numer());
    assert_eq!(actual.denom(), expected.denom());
    assert!(actual.denom().is_positive());
}

fn check(a: &BigRational, b: &BigRational) {
    canonical_equal(q_add(a, b, false), a + b);
    canonical_equal(q_add(a, b, true), a - b);
    canonical_equal(q_mul(a, b), a * b);
    if !b.is_zero() {
        canonical_equal(q_div(a, b), a / b);
    }
}

#[test]
fn identities_and_equal_denominators_match_independent_rational_arithmetic() {
    let huge: BigInt = (BigInt::one() << 1024_usize) + 17;
    let denominator: BigInt = (BigInt::one() << 257_usize) - 1;
    let mut values = vec![BigRational::zero(), BigRational::one(), -BigRational::one()];
    for n in [BigInt::from(2), BigInt::from(3), huge] {
        for d in [BigInt::one(), BigInt::from(2), denominator.clone()] {
            let a = BigRational::new(n.clone(), d);
            values.extend([a.clone(), -a]);
        }
    }
    for a in &values {
        for b in &values {
            check(a, b);
        }
    }
}

#[test]
fn seeded_wide_rationals_match_independent_arithmetic_and_canonical_form() {
    let mut state = 3209_u64;
    let mut integer = |bytes: usize| {
        let mut digits = Vec::with_capacity(bytes);
        for _ in 0..bytes {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            digits.push((state >> 32) as u8);
        }
        BigInt::from_bytes_le(Sign::Plus, &digits)
    };
    for i in 0..128 {
        let a = BigRational::new(integer(1 + i % 129), integer(1 + i % 65) + 1);
        let b = BigRational::new(integer(1 + i % 97), integer(1 + i % 63) + 1);
        check(&a, &b);
        check(&a, &-&b);
        check(&-&a, &b);
        check(&a, &a);
        check(&a, &-&a);
    }
}
