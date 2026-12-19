use super::*;

#[test]
fn word_modular_images_match_arbitrary_precision_remainders() {
    let magnitudes = [
        BigInt::from(0),
        BigInt::from(1),
        BigInt::from(i64::MAX),
        BigInt::from(i64::MAX) + 1,
        BigInt::from(u64::MAX),
        BigInt::from(u64::MAX) + 1,
        (BigInt::from(1) << 129usize) + 17,
    ];
    for magnitude in magnitudes {
        for n in [magnitude.clone(), -magnitude] {
            for p in [1, 2, 3, 5, 17, 65537, i64::MAX as u64, u64::MAX] {
                let expected = n.mod_floor(&BigInt::from(p)).to_u64().unwrap();
                assert_eq!(modp(&n, p), expected, "n={n}, p={p}");
                assert_eq!(divides(p, &n), expected == 0, "n={n}, p={p}");
            }
        }
    }
}

#[test]
fn direct_gcd_images_match_sparse_truncation_and_reconstruction() {
    use crate::rings::Gen;
    let ring = PolyRing::new(vec![Gen::named("direct_gcd_image")], Dom::ZZ);
    let wide = BigInt::from(1) << 160usize;
    let polynomials = [
        SPoly::zero(&ring),
        SPoly::one(&ring),
        SPoly::from_terms(
            &ring,
            [(vec![5], zz(6)), (vec![2], zz(-3)), (vec![0], zz(9))],
        ),
        SPoly::from_terms(&ring, [(vec![3], zz(15)), (vec![1], zz(-10))]),
        SPoly::from_terms(
            &ring,
            [(vec![4], zz(wide.clone())), (vec![0], zz(-wide + 17))],
        ),
    ];
    for f in &polynomials {
        for g in &polynomials {
            for p in [2, 3, 5, 17, 65537] {
                let fp = trunc(f, p).unwrap();
                let gp = trunc(g, p).unwrap();
                let expected = if fp.is_zero() && gp.is_zero() {
                    Err(PolyError::NotInvertible)
                } else {
                    let dense = gt::gf_gcd(&to_gf(&fp, p), &to_gf(&gp, p), p).unwrap();
                    trunc(&from_gf(&ring, &dense), p)
                };
                match (gf_gcd(f, g, p), expected) {
                    (Ok(actual), Ok(expected)) => assert_eq!(actual, expected, "p={p}"),
                    (Err(actual), Err(expected)) => {
                        assert_eq!(format!("{actual:?}"), format!("{expected:?}"))
                    }
                    (actual, expected) => panic!("image mismatch: {actual:?}, {expected:?}"),
                }
            }
        }
    }
}
