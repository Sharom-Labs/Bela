use super::*;
use crate::rings::{Gen, PolyRing, heugcd};
use num_traits::One as _;

fn ring(n: usize) -> std::sync::Arc<PolyRing> {
    PolyRing::new(
        (0..n).map(|i| Gen::named(&format!("x{i}"))).collect(),
        Dom::ZZ,
    )
}
fn random(ring: &std::sync::Arc<PolyRing>, state: &mut u64, count: usize, degree: usize) -> SPoly {
    let mut next = || {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state >> 32
    };
    SPoly::from_terms(
        ring,
        (0..count).map(|_| {
            let c = next() as i64 % 2001 - 1000;
            let m = (0..ring.ngens())
                .map(|_| next() as usize % (degree + 1))
                .collect();
            (m, Coef::Int(c.into()))
        }),
    )
    .add(&SPoly::one(ring))
}
fn normalized(mut h: SPoly) -> SPoly {
    if h.lc().as_int().is_negative() {
        h = h.neg();
    }
    h
}

#[test]
fn sparse_interpolation_matches_the_integer_heuristic() {
    for n in [2, 3] {
        for seed in 1..12 {
            let r = ring(n);
            let mut state = seed;
            let h = random(&r, &mut state, 4, 2);
            let a = random(&r, &mut state, 4, 2);
            let b = random(&r, &mut state, 4, 2);
            let f = h.mul(&a);
            let g = h.mul(&b);
            let got = certified(&f, &g, None).unwrap().expect("certified image");
            assert_eq!(got, heugcd(&f, &g).unwrap(), "n={n} seed={seed}");
        }
    }
}

#[test]
fn many_variables_do_not_materialize_a_dense_box() {
    for n in [5, 8, 12, 16] {
        let r = ring(n);
        let mut state = 1;
        let h = random(&r, &mut state, 6, 3);
        let a = random(&r, &mut state, 6, 3);
        let b = a.add(&SPoly::one(&r)); // A and A+1 are provably coprime.
        let f = h.mul(&a);
        let g = h.mul(&b);
        if n >= 8 {
            assert!(eligible(&f, &g));
        }
        let (got, cf, cg) = certified(&f, &g, None)
            .unwrap()
            .expect("sparse certificate");
        assert_eq!(got, normalized(h));
        assert_eq!(got.mul(&cf), f);
        assert_eq!(got.mul(&cg), g);
        let expected = (got, cf, cg);
        // The native operation's default leaf enters heugcd directly.
        assert_eq!(heugcd(&f, &g).unwrap(), expected);
        assert_eq!(f.cofactors(&g).unwrap(), expected);
    }
}

#[test]
fn contents_signs_monomials_and_large_crt_coefficients() {
    let r = ring(4);
    let prime = BigInt::from(2147483647u64);
    let huge = (BigInt::one() << 90usize) + &prime;
    let h = SPoly::from_terms(
        &r,
        [
            (vec![2, 0, 0, 1], Coef::Int(huge)),
            (vec![0, 1, 0, 0], Coef::Int(-&prime)),
            (vec![0, 0, 0, 0], Coef::Int(1.into())),
        ],
    );
    let a = SPoly::from_terms(
        &r,
        [
            (vec![1, 0, 0, 0], Coef::Int(1.into())),
            (vec![0, 0, 2, 0], Coef::Int(2.into())),
            (vec![0, 0, 0, 0], Coef::Int(1.into())),
        ],
    );
    let b = a.add(&SPoly::one(&r));
    let f = SPoly::from_terms(
        &r,
        h.mul(&a).terms.iter().map(|(m, c)| {
            let mut m = m.clone();
            m[1] += 3;
            m[3] += 1;
            (m, Dom::ZZ.mul(c, &Coef::Int((-6).into())))
        }),
    );
    let g = SPoly::from_terms(
        &r,
        h.mul(&b).terms.iter().map(|(m, c)| {
            let mut m = m.clone();
            m[1] += 2;
            m[3] += 4;
            (m, Dom::ZZ.mul(c, &Coef::Int(15.into())))
        }),
    );
    let expected = normalized(SPoly::from_terms(
        &r,
        h.terms.iter().map(|(m, c)| {
            let mut m = m.clone();
            m[1] += 2;
            m[3] += 1;
            (m, Dom::ZZ.mul(c, &Coef::Int(3.into())))
        }),
    ));
    let (got, cf, cg) = certified(&f, &g, None).unwrap().expect("CRT certificate");
    assert_eq!(got, expected);
    assert_eq!(got.mul(&cf), f);
    assert_eq!(got.mul(&cg), g);
}

#[test]
fn univariate_images_cannot_forget_coefficient_contents() {
    let r = ring(4);
    let h = SPoly::from_terms(
        &r,
        [
            (vec![0, 1, 0, 0], Coef::Int(1.into())),
            (vec![0, 0, 1, 0], Coef::Int(1.into())),
        ],
    );
    let a = SPoly::from_terms(
        &r,
        [
            (vec![1, 0, 0, 0], Coef::Int(1.into())),
            (vec![0, 0, 0, 1], Coef::Int(1.into())),
            (vec![0, 0, 0, 0], Coef::Int(1.into())),
        ],
    );
    let b = a.add(&SPoly::one(&r));
    let got = certified(&h.mul(&a), &h.mul(&b), None)
        .unwrap()
        .expect("coefficient factor");
    assert_eq!(got.0, h);
}

#[test]
fn small_inputs_keep_the_existing_dispatch() {
    let r = ring(3);
    let mut state = 7;
    let f = random(&r, &mut state, 6, 2);
    let g = random(&r, &mut state, 6, 2);
    assert!(!eligible(&f, &g));
    assert_eq!(f.cofactors(&g).unwrap(), heugcd(&f, &g).unwrap());
}

#[test]
fn singular_sparse_nodes_are_rejected() {
    assert!(inverse(&[3, 3], 1, 101).is_none());
    assert!(inverse(&[0], 1, 101).is_none());
    let inv = inverse(&[2, 5, 9], 1, 101).unwrap();
    let coefficients = [7, 11, 23];
    let images: Vec<_> = (1..=3)
        .map(|power| {
            (0..3).fold(0, |v, i| {
                zmod::add(
                    v,
                    zmod::mul(coefficients[i], zmod::pow([2, 5, 9][i], power, 101), 101),
                    101,
                )
            })
        })
        .collect();
    assert_eq!(
        inv.iter()
            .map(|row| dot(row, &images, 101))
            .collect::<Vec<_>>(),
        coefficients
    );
}

#[test]
fn leading_coefficient_bad_primes_are_skipped_and_budgets_fall_back() {
    let r = ring(4);
    let a = SPoly::generator(&r, 0)
        .add(&SPoly::generator(&r, 1))
        .add(&SPoly::generator(&r, 2));
    let b = a.add(&SPoly::one(&r));
    for count in [1, 8] {
        let coefficient = Primes::new()
            .take(count)
            .map(BigInt::from)
            .product::<BigInt>();
        let h = SPoly::from_terms(
            &r,
            [
                (vec![2, 0, 0, 0], Coef::Int(coefficient)),
                (vec![0, 0, 0, 0], Coef::Int(1.into())),
            ],
        );
        let f = h.mul(&a);
        let g = h.mul(&b);
        let result = certified(&f, &g, None).unwrap();
        if count == 1 {
            assert_eq!(result.unwrap().0, h);
        } else {
            assert!(result.is_none());
            assert_eq!(f.cofactors(&g).unwrap().0, h);
        }
    }
}

#[test]
fn shear_exponent_overflow_is_a_rejected_guess_not_a_panic() {
    let r = ring(4);
    let f = SPoly::from_terms(
        &r,
        [
            (vec![usize::MAX, 1, 0, 0], Coef::Int(1.into())),
            (vec![0, 0, 0, 0], Coef::Int(1.into())),
        ],
    );
    assert!(Input::shear(&f, &[1, 1, 1, 1]).is_none());
    assert!(certified(&f, &f, None).unwrap().is_none());
    let homogeneous = SPoly::from_terms(
        &r,
        [
            (vec![usize::MAX - 4, 0, 0, 0], Coef::Int(1.into())),
            (vec![0, usize::MAX - 5, 0, 0], Coef::Int(1.into())),
        ],
    );
    assert!(Input::shear(&homogeneous, &[1, 1, 1, 1]).is_none());
    assert!(
        certified(&homogeneous, &homogeneous, None)
            .unwrap()
            .is_none()
    );
}

#[test]
fn coprime_images_certify_the_unit_gcd() {
    let r = ring(8);
    let mut state = 47;
    let a = random(&r, &mut state, 6, 3);
    let b = a.add(&SPoly::one(&r));
    assert_eq!(
        certified(&a, &b, None).unwrap().unwrap(),
        (SPoly::one(&r), a, b)
    );
}

#[test]
fn accidental_specialization_factors_are_rejected() {
    let r = ring(4);
    let x = SPoly::generator(&r, 0);
    let y = SPoly::generator(&r, 1);
    let z = SPoly::generator(&r, 2);
    let a = x.add(&y).sub(&SPoly::ground(&r, Coef::Int(37.into())));
    let b = a.add(&z).sub(&SPoly::ground(&r, Coef::Int(53.into())));
    let h = x.add(&SPoly::ground(&r, Coef::Int(2.into())));
    let f = h.mul(&a);
    let g = h.mul(&b);
    let ff = Input::shear(&f, &[1, 2, 3, 4]).unwrap();
    let gg = Input::shear(&g, &[1, 2, 3, 4]).unwrap();
    // At the first base point both cofactors acquire t-1; moving the
    // first interpolation coordinate removes it. Do not feed that degree
    // or sparse skeleton into integer reconstruction.
    assert!(interpolate(&ff, &gg, &vec![0; 4], &BigInt::one(), 2147483647, 0).is_none());
    assert_eq!(certified(&f, &g, None).unwrap().unwrap().0, h);
}
