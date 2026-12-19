use super::*;
use num_traits::One;

fn rational(x: &Dyadic) -> BigRational {
    // new_raw checks that our representation is already canonical too:
    // BigRational equality compares stored normalized numerator/denominator.
    BigRational::new_raw(x.numer.clone(), BigInt::one() << x.shift)
}

#[test]
fn exact_arithmetic_and_order_match_rationals() {
    crate::test_support::install_subsystems();
    for bits in [0, 1, 31, 64, 127, 511, 1024] {
        for a in [-12, -1, 0, 1, 24] {
            for b in [-9, 0, 2, 17] {
                for difference in [0, 1, 13] {
                    let x = Dyadic::new(BigInt::from(a), bits);
                    let y = Dyadic::new(BigInt::from(b), bits + difference);
                    let qx = BigRational::new(a.into(), BigInt::one() << bits);
                    let qy = BigRational::new(b.into(), BigInt::one() << (bits + difference));
                    assert_eq!(rational(&x), qx);
                    assert_eq!(rational(&y), qy);
                    assert_eq!(rational(&x.add(&y)), &qx + &qy);
                    assert_eq!(rational(&x.sub(&y)), &qx - &qy);
                    assert_eq!(rational(&x.mul(&y)), &qx * &qy);
                    assert_eq!(rational(&x.abs()), qx.abs());
                    assert_eq!(x.cmp(&y), qx.cmp(&qy));
                }
            }
        }
    }
    assert!(Dyadic::from_rational(&BigRational::new(1.into(), 3.into())).is_none());
    assert_eq!(
        Dyadic::from_rational(&BigRational::new(3.into(), 8.into())),
        Some(Dyadic::new(3.into(), 3))
    );
}
