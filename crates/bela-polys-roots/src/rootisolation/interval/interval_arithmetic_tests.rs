use super::*;

fn check(interval: &RealInterval) {
    let (a, b) = interval.as_tuple();
    assert_eq!(interval.dx(), &b - &a);
    let center = interval.center();
    assert_eq!(center, (&a + &b) / two());
    assert_eq!(interval.max_denom(), a.denom().max(b.denom()).clone());
    assert_eq!(
        num_integer::Integer::gcd(center.numer(), center.denom()),
        BigInt::one()
    );
    let [a, b, c, d] = interval.mobius();
    assert_eq!(interval.unit_determinant, (a * d - b * c).abs().is_one());
}

#[test]
fn direct_bounds_match_endpoint_arithmetic() {
    let mut state = 73u64;
    for _ in 0..1000 {
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            BigInt::from(state)
        };
        let parts = [next(), next(), next() + 1, next() + 1];
        for neg in [false, true] {
            check(&RealInterval::from_parts(parts.clone(), neg, vec![]));
        }
    }
    // Non-positive denominators keep the existing endpoint fallback.
    for parts in [[1, 2, -2, -3], [2, 1, -3, -2], [0, 1, 1, 1]] {
        for neg in [false, true] {
            check(&RealInterval::from_parts(
                parts.map(BigInt::from),
                neg,
                vec![],
            ));
        }
    }
}

#[test]
fn large_unimodular_bounds_and_collapsed_rational_roots() {
    let mut parts = [1, 2, 1, 1].map(BigInt::from);
    for i in 0..2048 {
        if i < 16 || i % 64 == 0 {
            for neg in [false, true] {
                check(&RealInterval::from_parts(parts.clone(), neg, vec![]));
            }
        }
        let [a, b, c, d] = parts;
        parts = [b.clone(), a + b, d.clone(), c + d];
    }
    for (start, end, coefficients) in [(1, 2, [2, -3]), (-2, -1, [2, 3])] {
        let interval = RealInterval::new(
            &BigRational::from_integer(start.into()),
            &BigRational::from_integer(end.into()),
            &coefficients.map(BigInt::from),
        )
        .unwrap()
        .refine_step(4);
        check(&interval);
        assert!(interval.dx().is_zero());
        assert!(!interval.unit_determinant);
    }
}

#[test]
fn refined_and_mirrored_intervals_match_endpoint_arithmetic() {
    for neg in [false, true] {
        let (a, b) = if neg { (-2, -1) } else { (1, 2) };
        let mut interval = RealInterval::new(
            &BigRational::from_integer(a.into()),
            &BigRational::from_integer(b.into()),
            &[1.into(), 0.into(), (-2).into()],
        )
        .unwrap();
        for _ in 0..200 {
            check(&interval);
            interval = interval.refine();
        }
    }
}
