use super::*;

#[test]
fn wide_sparse_right_columns_match_independent_rational_products() {
    let rat = |n: i64, d: i64| Coef::Rat(BigRational::new(n.into(), d.into()));
    let b: Rows = (0..4)
        .map(|i| (0..64).map(|k| rat(i + k + 1, 13)).collect())
        .collect();
    let mut c = vec![vec![Dom::QQ.zero(); 5]; 64];
    for j in 0..5 {
        c[3 * j + 1][j] = rat(j as i64 + 1, 7);
        c[3 * j + 7][j] = rat(-(j as i64 + 2), 11);
    }
    let mut a: Rows = (0..4)
        .map(|i| (0..5).map(|j| rat(i + j + 1, 17)).collect())
        .collect();
    let mut expected = a.clone();
    for (i, row) in expected.iter_mut().enumerate() {
        for (j, entry) in row.iter_mut().enumerate() {
            let (p, q) = (3 * j + 1, 3 * j + 7);
            *entry = Coef::Rat(
                entry.as_rat()
                    + b[i][p].as_rat() * c[p][j].as_rat()
                    + b[i][q].as_rat() * c[q][j].as_rat(),
            );
        }
    }
    imatmul(&mut a, &b, &c, &Dom::QQ);
    assert_eq!(a, expected);
}

#[test]
fn floating_zero_times_infinity_is_not_elided() {
    let domain = Dom::RR(53);
    let infinity = Coef::Real(Box::new(bela_mp::mpf::Mpf::inf()), 53);
    let mut accumulator = vec![vec![domain.zero()]];
    imatmul(
        &mut accumulator,
        &[vec![domain.zero()]],
        &[vec![infinity]],
        &domain,
    );
    let Coef::Real(value, _) = &accumulator[0][0] else {
        panic!("real result expected")
    };
    assert!(value.is_nan());
}

#[test]
fn sparse_aware_products_preserve_accumulation_and_dense_reference_order() {
    let mut seed = 733_u64;
    for k in [Dom::ZZ, Dom::QQ, Dom::RR(53)] {
        for m in 0..5 {
            for inner in 0..7 {
                for n in 0..6 {
                    for density in [1, 3, 7] {
                        let mut make = |rows, cols| {
                            (0..rows)
                                .map(|_| {
                                    (0..cols)
                                        .map(|_| {
                                            seed = seed
                                                .wrapping_mul(6364136223846793005)
                                                .wrapping_add(1);
                                            if (seed >> 32) % 8 < density {
                                                let value =
                                                    k.from_int(((seed >> 16) % 15) as i64 - 7);
                                                if matches!(k, Dom::QQ | Dom::RR(_)) {
                                                    k.quo(
                                                        &value,
                                                        &k.from_int(((seed >> 8) % 7) as i64 + 1),
                                                    )
                                                    .unwrap()
                                                } else {
                                                    value
                                                }
                                            } else {
                                                k.zero()
                                            }
                                        })
                                        .collect::<Vec<_>>()
                                })
                                .collect::<Rows>()
                        };
                        let b = make(m, inner);
                        let c = make(inner, n);
                        let mut a = make(m, n); // nonzero starting accumulator
                        let mut expected = a.clone();
                        let cols = c.first().map_or(0, Vec::len);
                        for (bi, ai) in b.iter().zip(&mut expected) {
                            for (j, value) in ai.iter_mut().take(cols).enumerate() {
                                for (x, row) in bi.iter().zip(&c) {
                                    *value = k.add(value, &k.mul(x, &row[j]));
                                }
                            }
                        }
                        imatmul(&mut a, &b, &c, &k);
                        assert_eq!(a, expected, "domain={}, m={m}, k={inner}, n={n}", k.name());
                    }
                }
            }
        }
    }
}
