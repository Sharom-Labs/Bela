use super::*;

fn same(x: &DMat, delta: &Q, transform: bool, bound: Option<&BigInt>) {
    let expected = super::super::lll_inner(x, delta, transform, bound);
    let actual = super::super::lll_dispatch(x, delta, transform, bound);
    assert_eq!(format!("{actual:?}"), format!("{expected:?}"), "{x:?}");
}

#[test]
fn arrowhead_determinants_match_elimination() {
    for m in [2, 3, 8, 20, 40] {
        for scale in [-66, 1, 66] {
            let mut y = vec![vec![BigInt::zero(); m]; m];
            for (i, row) in y.iter_mut().enumerate() {
                if i + 1 < m {
                    row[i] = scale.into();
                }
                row[m - 1] = (BigInt::one() << (73 + i)) - (i * 97 + 3);
            }
            let one = BigInt::one();
            assert_eq!(
                arrowhead_gram(&y, m, &one).unwrap(),
                general_gram(&y, m, &one).unwrap()
            );
            y[1][0] = 1.into();
            assert!(arrowhead_gram(&y, m, &one).is_none());
            assert_eq!(
                gram(&y, m, &one).unwrap(),
                general_gram(&y, m, &one).unwrap()
            );
        }
    }
}

#[test]
fn wide_and_log_derivative_lattices_match_reference() {
    for m in [8, 20] {
        let mut rows = vec![vec![Coef::Int(0.into()); m + 1]; m + 1];
        for (i, row) in rows.iter_mut().take(m).enumerate() {
            row[i] = Coef::Int(66.into());
            row[m] = Coef::Int((BigInt::from(i * 73 + 17) << (180 + i)) + i);
        }
        rows[m][m] = Coef::Int(BigInt::one() << 256usize);
        let x = DMat::new(rows, m + 1, m + 1, Dom::ZZ);
        same(
            &x,
            &Q::new(3.into(), 4.into()),
            false,
            Some(&BigInt::from(100_000)),
        );
        let bound = BigInt::from(100_000);
        let scaled = super::super::scaled_recombination_lll(&x, &bound, &BigInt::from(66)).unwrap();
        let exact = super::super::lll_inner(&x, &Q::new(3.into(), 4.into()), false, Some(&bound))
            .unwrap()
            .0;
        assert_eq!(scaled.a, exact.a);
        let wide = DMat::new(x.a[..m].to_vec(), m, m + 1, Dom::ZZ);
        same(&wide, &Q::new(3.into(), 4.into()), true, None);
    }
}

#[test]
fn float_rounding_ties_overflow_and_rank_errors_match_reference() {
    for bits in [1, 52, 53, 60, 128, 2048] {
        let big = BigInt::one() << bits;
        for tail in [-3, -1, 0, 1, 3] {
            let x = DMat::new(
                vec![
                    vec![Coef::Int(2.into()), Coef::Int(0.into())],
                    vec![Coef::Int(&big + tail), Coef::Int(1.into())],
                ],
                2,
                2,
                Dom::ZZ,
            );
            same(&x, &Q::new(3.into(), 4.into()), true, None);
            same(
                &x,
                &Q::new(3.into(), 4.into()),
                false,
                Some(&BigInt::from(1000)),
            );
            let dependent = DMat::new(
                vec![
                    vec![Coef::Int(1.into()), Coef::Int(0.into())],
                    vec![Coef::Int(&big + 31), Coef::Int(0.into())],
                ],
                2,
                2,
                Dom::ZZ,
            );
            same(&dependent, &Q::new(3.into(), 4.into()), true, None);
        }
    }
    for rows in [
        vec![vec![0, 0]],
        vec![vec![0, 0], vec![1, 0]],
        vec![vec![1, 2], vec![2, 4]],
    ] {
        let m = rows.len();
        let x = DMat::new(
            rows.into_iter()
                .map(|r| r.into_iter().map(|v| Coef::Int(v.into())).collect())
                .collect(),
            m,
            2,
            Dom::ZZ,
        );
        for delta in [
            qi(0),
            qi(1),
            Q::new(1.into(), 4.into()),
            Q::new(3.into(), 4.into()),
        ] {
            same(&x, &delta, true, None);
        }
    }
}

#[test]
fn ordered_basis_transform_and_removal_match_rational_reference() {
    let mut seed = 123456789u64;
    for m in 0..=9 {
        for extra in [0, 1, 5] {
            for trial in 0..12 {
                let n = m + extra;
                let rows = (0..m)
                    .map(|i| {
                        (0..n)
                            .map(|j| {
                                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                                let mut v = BigInt::from(((seed >> 32) % 101) as i64 - 50);
                                if trial % 3 == 0 {
                                    v <<= 80 + i + j;
                                }
                                Coef::Int(v)
                            })
                            .collect()
                    })
                    .collect();
                let x = DMat::new(rows, m, n, Dom::ZZ);
                for delta in [Q::new(3.into(), 4.into()), Q::new(99.into(), 100.into())] {
                    same(&x, &delta, true, None);
                    same(&x, &delta, false, Some(&BigInt::from(1000)));
                }
            }
        }
    }
}
