use super::*;

#[test]
fn astronomical_exponents_fail_without_allocating() {
    for exp in [1_i64 << 50, -(1_i64 << 50)] {
        for sign in [0, 1] {
            let value = Mpf {
                sign,
                man: BigInt::one(),
                exp: exp.into(),
                bc: 1,
            };
            for limit in [false, true] {
                assert_eq!(
                    to_rational(&value, &max_denom(53), limit),
                    Err(PolyError::Memory)
                );
            }
        }
    }
}

#[test]
fn exponent_shift_overflow_precedes_allocation_failure() {
    // `1 << 2**64` is too large for 3.14 but not for 3.12/3.13's
    // integers; `1 << 2**70` is too large for every version.
    for (bits, error) in [
        (64, PolyError::ShiftOverflow),
        (70, PolyError::Overflow("too many digits in integer".into())),
    ] {
        let huge: BigInt = BigInt::one() << bits;
        for exp in [huge.clone(), -huge] {
            for sign in [0, 1] {
                let value = Mpf {
                    sign,
                    man: BigInt::one(),
                    exp: exp.clone().into(),
                    bc: 1,
                };
                for limit in [false, true] {
                    assert_eq!(
                        to_rational(&value, &max_denom(53), limit),
                        Err(error.clone())
                    );
                }
            }
        }
    }
}

#[test]
fn ordinary_exact_and_limited_conversions() {
    let value = mp::from_rational(&BigInt::one(), &BigInt::from(8), 53, RND).unwrap();
    assert_eq!(
        to_rational(&value, &max_denom(53), true).unwrap(),
        (BigInt::one(), BigInt::from(8))
    );
    let value = mp::from_rational(&BigInt::one(), &BigInt::from(3), 53, RND).unwrap();
    assert_eq!(
        to_rational(&value, &max_denom(53), true).unwrap(),
        (BigInt::one(), BigInt::from(3))
    );
    assert_eq!(
        to_rational(&value, &max_denom(53), false).unwrap(),
        mp::to_rational(&value).unwrap()
    );
}
