use super::*;

fn triangular(negative: bool) -> DMat {
    let rows = (0..32)
        .map(|i| {
            (0..32)
                .map(|j| {
                    let x: i64 = if i > j {
                        0
                    } else if i == j {
                        (i + 2) * if negative && i == 0 { -1 } else { 1 }
                    } else {
                        (i * 17 + j * 5) % 13 - 6
                    };
                    BigInt::from(x)
                })
                .collect()
        })
        .collect();
    to_dmat(rows, 32, 32)
}

#[test]
fn certified_modular_hnf_matches_classical() {
    for negative in [false, true] {
        let a = triangular(negative);
        for rep in [Rep::Dense(a.clone()), Rep::Sparse(a.to_sparse())] {
            assert_eq!(
                hermite_normal_form(&rep).unwrap(),
                hermite_normal_form_classical(&rep).unwrap()
            );
        }
    }
}

#[test]
fn hnf_rectangular_and_singular_minor_fallbacks() {
    for offset in [0, 3] {
        let mut rows = vec![vec![BigInt::zero(); 35]; 32];
        for (i, row) in rows.iter_mut().enumerate() {
            row[i + offset] = BigInt::from(1);
        }
        let rep = Rep::Dense(to_dmat(rows, 32, 35));
        assert_eq!(
            hermite_normal_form(&rep).unwrap(),
            hermite_normal_form_classical(&rep).unwrap()
        );
    }
    let mut a = triangular(false);
    a.a[31][31] = Coef::Int(BigInt::zero());
    let rep = Rep::Dense(a);
    assert_eq!(
        hermite_normal_form(&rep).unwrap(),
        hermite_normal_form_classical(&rep).unwrap()
    );
}

#[test]
fn smith_hnf_preconditioner_keeps_invariants_and_transformations() {
    for negative in [false, true] {
        let mut a = triangular(negative);
        for (i, row) in a.a.iter_mut().enumerate() {
            for (j, value) in row.iter_mut().enumerate() {
                if i != j {
                    *value = Coef::Int(BigInt::zero());
                }
            }
        }
        for full in [false, true] {
            let mut input = a.a.clone();
            let mut original = a.a.clone();
            assert_eq!(
                smith_normal_decomp(&mut input, &Dom::ZZ, 32, 32, full).unwrap(),
                smith_normal_decomp_classical(&mut original, &Dom::ZZ, 32, 32, full).unwrap()
            );
        }
    }
}

#[test]
fn modular_smith_matches_integer_invariants() {
    let mut seed = 17u64;
    for size in 2..8 {
        for _ in 0..30 {
            let rows: Rows = (0..size)
                .map(|_| {
                    (0..size)
                        .map(|_| {
                            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                            Coef::Int(BigInt::from(((seed >> 32) % 11) as i64 - 5))
                        })
                        .collect()
                })
                .collect();
            let a = DMat::new(rows.clone(), size, size, Dom::ZZ);
            let Coef::Int(det) = a.det().unwrap() else {
                unreachable!()
            };
            if det.is_zero() {
                continue;
            }
            let expected =
                smith_normal_decomp_classical(&mut rows.clone(), &Dom::ZZ, size, size, false)
                    .unwrap()
                    .0;
            for scale in [1, 3, 10] {
                let d = det.abs() * scale;
                let mut reduced: Rows = rows
                    .iter()
                    .map(|r| r.iter().cloned().map(|v| residue(v, Some(&d))).collect())
                    .collect();
                let (actual, _) =
                    smith_normal_decomp_inner(&mut reduced, &Dom::ZZ, size, size, false, Some(&d))
                        .unwrap();
                let actual: Vec<_> = actual
                    .into_iter()
                    .map(|v| Coef::Int(v.as_int().gcd(&d)))
                    .collect();
                assert_eq!(actual, expected);
            }
        }
    }
}
