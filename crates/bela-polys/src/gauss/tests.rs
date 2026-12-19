use super::*;
use crate::domain::{Coef, Dom};

fn assert_canonical(actual: &GRat, expected: &GRat) {
    for (got, want) in [(&actual.0, &expected.0), (&actual.1, &expected.1)] {
        assert_eq!(got.numer(), want.numer());
        assert_eq!(got.denom(), want.denom());
        assert!(got.denom().is_positive());
    }
}

fn check(a: GRat, b: GRat) {
    let expected_mul = (&a.0 * &b.0 - &a.1 * &b.1, &a.0 * &b.1 + &a.1 * &b.0);
    assert_canonical(&gr_mul(&a, &b), &expected_mul);
    if !b.0.is_zero() || !b.1.is_zero() {
        let norm = &b.0 * &b.0 + &b.1 * &b.1;
        let expected_div = (
            (&a.0 * &b.0 + &a.1 * &b.1) / &norm,
            (&a.1 * &b.0 - &a.0 * &b.1) / &norm,
        );
        assert_canonical(&gr_div(&a, &b), &expected_div);
    }
    let ca = Coef::GRat(Box::new(a.clone()));
    let cb = Coef::GRat(Box::new(b.clone()));
    for (got, expected) in [
        (Dom::QQ_I.add(&ca, &cb), (&a.0 + &b.0, &a.1 + &b.1)),
        (Dom::QQ_I.sub(&ca, &cb), (&a.0 - &b.0, &a.1 - &b.1)),
    ] {
        let Coef::GRat(got) = got else {
            panic!("Gaussian result")
        };
        assert_canonical(&got, &expected);
    }
    let denominator = BigRational::from_integer(gr_denom(&a));
    assert_eq!(
        gr_numer(&a),
        (
            (&a.0 * &denominator).to_integer(),
            (&a.1 * &denominator).to_integer(),
        )
    );
}

#[test]
fn rational_arithmetic_matches_reference_and_stays_canonical() {
    let rational = |n: i64, d: i64| BigRational::new(n.into(), d.into());
    // Signs, zeros, shared denominators and cross-cancellation.
    for n in -8..=8 {
        for d in 1..=9 {
            let a = (rational(n, d), rational(1 - n, d + 1));
            for b in [
                (rational(n + 1, d + 1), rational(n - 1, d)),
                (rational(0, 1), rational(n, d)),
                (rational(n, d), rational(0, 1)),
                (a.0.clone(), -a.1.clone()),
            ] {
                check(a.clone(), b);
            }
        }
    }
    // Exercise the multi-limb gcd path used by exact CC polynomial GCDs.
    for bits in [80, 257, 1024] {
        let large = (BigInt::one() << bits) - 1;
        let a = (
            BigRational::new(&large * 7, BigInt::from(15)),
            BigRational::new(BigInt::from(-13), &large * 3),
        );
        check(a.clone(), (-a.1.clone(), a.0.clone()));
        check(a.clone(), (a.0.clone(), -a.1.clone()));
    }
}

#[test]
#[should_panic(expected = "division by zero")]
fn rational_division_by_zero_still_panics() {
    let zero = (BigRational::zero(), BigRational::zero());
    gr_div(&zero, &zero);
}
