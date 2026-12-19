use super::*;

#[test]
fn constant_inverse_matches_polynomial_euclid() {
    let rational = |n: i64, d: i64| BigRational::new(n.into(), d.into());
    let moduli = [
        vec![rational(1, 1), rational(0, 1)],
        vec![rational(1, 1), rational(0, 1), rational(-2, 1)],
        vec![rational(-3, 7), rational(5, 2), rational(9, 11)],
        vec![rational(1, 1), rational(0, 1), rational(0, 1)],
    ];
    for modulus in moduli {
        for numerator in [-129, -17, -1, 1, 2, 17, 129] {
            for denominator in [1, 2, 17, 131] {
                let a = vec![rational(numerator, denominator)];
                let expected = unq(dup_invert(&q(&a), &q(&modulus), &Dom::QQ).unwrap());
                assert_eq!(inverse(&a, &modulus).unwrap(), expected);
            }
        }
        let raw = vec![BigRational::new_raw(6.into(), (-14).into())];
        assert_eq!(inverse(&raw, &modulus).unwrap(), vec![rational(-7, 3)]);
        assert!(matches!(
            inverse(&vec![], &modulus),
            Err(PolyError::NotInvertible)
        ));
    }
}

#[test]
fn nonconstant_and_constant_modulus_paths_keep_polynomial_euclid() {
    let rational = |n: i64| BigRational::from_integer(n.into());
    for (a, modulus) in [
        (
            vec![rational(1), rational(1)],
            vec![rational(1), rational(0), rational(-2)],
        ),
        (vec![rational(1)], vec![rational(1)]),
        (
            vec![rational(0)],
            vec![rational(1), rational(0), rational(-2)],
        ),
    ] {
        let expected = dup_invert(&q(&a), &q(&modulus), &Dom::QQ).map(unq);
        match (inverse(&a, &modulus), expected) {
            (Ok(actual), Ok(expected)) => assert_eq!(actual, expected),
            (Err(actual), Err(expected)) => {
                assert_eq!(format!("{actual:?}"), format!("{expected:?}"))
            }
            (actual, expected) => panic!("inverse mismatch: {actual:?}, {expected:?}"),
        }
    }
}
