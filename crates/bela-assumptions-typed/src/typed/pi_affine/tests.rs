use super::*;
use proptest::prelude::*;

fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(n.into(), d.into())
}

#[test]
fn near_pi_bound_is_refined_or_declined_never_rounded_to_equality() {
    let truncated: Int = "31415926535897932384626433832795028841971".parse().unwrap();
    let scale = Int::from(10).pow(40);
    let pi = PiAffine::new(q(0, 1), q(1, 1));
    let below_rational = BigRational::new(truncated.clone(), scale.clone());
    let below = PiAffine::new(below_rational.clone(), q(0, 1));
    let above = PiAffine::new(BigRational::new(truncated + 1, scale), q(0, 1));
    assert_eq!(
        pi.compare(&below, Some(64), || false),
        Err(PiComparisonError::PrecisionLimit)
    );
    assert_eq!(
        pi.compare(&below, Some(256), || false),
        Ok(Ordering::Greater)
    );
    assert_eq!(pi.compare(&above, Some(256), || false), Ok(Ordering::Less));
    assert_eq!(
        pi.compare(&above, None, || true),
        Err(PiComparisonError::Interrupted)
    );

    let small = PiAffine::new(-&below_rational, q(1, 1));
    let negative = PiAffine::new(below_rational, q(-1, 1));
    assert_eq!(
        small.floor_ceil(Some(64), || false),
        Err(PiComparisonError::PrecisionLimit)
    );
    assert_eq!(
        negative.floor_ceil(None, || true),
        Err(PiComparisonError::Interrupted)
    );
    assert_eq!(
        small.floor_ceil(Some(256), || false),
        Ok((0.into(), 1.into()))
    );
    assert_eq!(
        negative.floor_ceil(Some(256), || false),
        Ok(((-1).into(), 0.into()))
    );
}

#[test]
fn rational_endpoints_can_be_rounded_without_a_precision_budget() {
    for (number, expected) in [(q(-2, 3), (-1, 0)), (q(2, 1), (2, 2))] {
        let endpoint = PiAffine::new(number, q(0, 1));
        assert_eq!(
            endpoint.floor_ceil(Some(0), || true),
            Ok((expected.0.into(), expected.1.into()))
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]
    #[test]
    fn integer_bounds_agree_with_classical_rational_pi_bounds(
        offset in -20i64..=20,
        coefficient in (-10i64..=10).prop_filter("nonzero", |b| *b != 0),
    ) {
        let a = q(offset, 3);
        let b = q(coefficient, 7);
        let edge1 = &a + &b * q(3, 1);
        let edge2 = &a + &b * q(22, 7);
        let low = edge1.clone().min(edge2.clone()).floor().to_integer();
        let high = edge1.max(edge2).ceil().to_integer();
        let (floor, ceil) = PiAffine::new(a, b).floor_ceil(Some(64), || false).unwrap();
        prop_assert!(low <= floor && ceil <= high);
        prop_assert_eq!(ceil - floor, Int::from(1));
    }
    #[test]
    fn adding_a_common_offset_and_rescaling_preserve_a_certified_order(
        offset in -20i64..=20,
        coefficient in -10i64..=10,
        magnitude in 1i64..=15,
        negative in any::<bool>(),
    ) {
        // Classical exact bounds 3 < π < 22/7 give an independent order.
        let scale = q(if negative { -magnitude } else { magnitude }, 7);
        let shift = q(coefficient, 3);
        let base = PiAffine::new(q(offset, 2), shift.clone());
        let shifted_pi = PiAffine::new(q(offset, 2), &shift + &scale);
        for (rational, order) in [(q(3, 1), Ordering::Greater), (q(22, 7), Ordering::Less)] {
            let comparison = PiAffine::new(q(offset, 2) + &scale * rational, shift.clone());
            let expected = if negative { order.reverse() } else { order };
            prop_assert_eq!(shifted_pi.compare(&comparison, Some(64), || false), Ok(expected));
            prop_assert_eq!(comparison.compare(&shifted_pi, Some(64), || false), Ok(expected.reverse()));
            prop_assert_eq!(comparison.compare(&base, Some(0), || false),
                Ok(if negative { Ordering::Less } else { Ordering::Greater }));
        }
        let equivalent = PiAffine::new(q(offset * 2, 4), q(coefficient * 2, 6));
        prop_assert_eq!(base.compare(&equivalent, Some(0), || false), Ok(Ordering::Equal));
        prop_assert_eq!(base, equivalent);
    }
}
