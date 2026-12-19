use super::*;
use crate::galoistools::{gf_factor_sqf, gf_sqf_p};

/// Product over all sign choices of x + sqrt(2) +/- sqrt(3) +/- ... .
/// Construct by norms E(x)^2-p*O(x)^2; no factorization oracle is used.
fn swinnerton(n: usize) -> Dup {
    let mut f = vec![cz(1), cz(0), cz(-2)];
    for p in [3u32, 5, 7, 11, 13, 17].into_iter().take(n - 1) {
        let degree = f.len() - 1;
        let mut e = vec![BigInt::zero(); degree + 1];
        let mut o = e.clone();
        for (i, a) in f.iter().rev().enumerate() {
            let mut choose = BigInt::one();
            for j in 0..=i {
                let y = i - j;
                let value = z(a) * &choose * BigInt::from(p).pow((y / 2) as u32);
                if y % 2 == 0 {
                    e[j] += value;
                } else {
                    o[j] += value;
                }
                if j < i {
                    choose = choose * (i - j) / (j + 1);
                }
            }
        }
        let poly = |v: Vec<BigInt>| dup_strip(v.into_iter().rev().map(cz).collect::<Vec<_>>());
        f = dup_sub(
            &dup_sqr(&poly(e), &ZZ),
            &dup_mul_ground(&dup_sqr(&poly(o), &ZZ), &cz(p), &ZZ),
            &ZZ,
        );
    }
    f
}

fn modular(f: &[Coef]) -> (u64, Vec<Dup>) {
    for p in [
        3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61,
    ] {
        if z(&f[0]).mod_floor(&BigInt::from(p)).is_zero() {
            continue;
        }
        let ff = gf_from_int_poly(f, p);
        if !gf_sqf_p(&ff, p).unwrap() {
            continue;
        }
        let (_, fs) =
            gf_factor_sqf(&ff, p, crate::galoistools::GfFactorMethod::Zassenhaus).unwrap();
        return (p, fs.iter().map(|g| gf_to_int_poly(g, p, true)).collect());
    }
    panic!("no good prime");
}

#[test]
fn swinnerton_dyer_irreducibility_is_certified_by_lattice() {
    for n in [5, 6] {
        let f = swinnerton(n);
        let (p, fs) = modular(&f);
        assert!(fs.len() >= 16);
        assert_eq!(recombine(&f, &fs, p, 1).unwrap(), Some(vec![f.clone()]));
        assert_eq!(dup_zz_zassenhaus(&f).unwrap(), vec![f]);
    }
}

#[test]
fn reducible_shifted_norms_are_not_declared_irreducible() {
    let a = swinnerton(4);
    let b = crate::densetools::dup_shift(&a, &cz(1), &ZZ);
    let f = dup_mul(&a, &b, &ZZ);
    let (p, fs) = modular(&f);
    let mut result = recombine(&f, &fs, p, 1).unwrap().expect("lattice split");
    let mut expected = vec![a, b];
    result.sort_by(|a, b| a.iter().map(z).cmp(b.iter().map(z)));
    expected.sort_by(|a, b| a.iter().map(z).cmp(b.iter().map(z)));
    assert_eq!(result, expected);
}

#[test]
fn nonmonic_factors_reconstruct_exactly() {
    // Integer linear factors exercise a nontrivial leading coefficient and
    // singleton incidence classes at a good prime.
    let mut f = vec![ZZ.one()];
    let expected: Vec<_> = (1..=12).map(|i| vec![cz(i + 1), cz(1)]).collect();
    for g in &expected {
        f = dup_mul(&f, g, &ZZ);
    }
    let (p, fs) = modular(&f);
    let mut result = recombine(&f, &fs, p, 1).unwrap().expect("linear split");
    let mut expected = expected;
    result.sort_by(|a, b| a.iter().map(z).cmp(b.iter().map(z)));
    expected.sort_by(|a, b| a.iter().map(z).cmp(b.iter().map(z)));
    assert_eq!(result, expected);
}

#[test]
fn constant_modular_factor_is_not_a_certified_split() {
    assert_eq!(
        recombine(&[ZZ.one(), ZZ.one()], &[vec![ZZ.one()]], 3, 1).unwrap(),
        None
    );
}

#[test]
fn column_classes_require_integer_not_rational_projection() {
    let basis = vec![
        vec![BigInt::from(2), BigInt::from(2), BigInt::from(0)],
        vec![BigInt::from(0), BigInt::from(0), BigInt::from(6)],
    ];
    assert_eq!(classes(&basis, 3), vec![vec![0, 1], vec![2]]);
    let m = matrix(
        vec![
            vec![2.into(), 2.into(), 0.into(), 9.into()],
            vec![0.into(), 0.into(), 6.into(), 7.into()],
        ],
        4,
    );
    let projected = project(&m, 3).unwrap();
    assert_eq!(classes(&projected, 3), vec![vec![0, 1], vec![2]]);
    assert!(
        projected
            .iter()
            .all(|row| row[0].mod_floor(&BigInt::from(2)).is_zero()
                && row[2].mod_floor(&BigInt::from(6)).is_zero())
    );
}

#[test]
fn exact_lll_removal_retains_short_indicator_past_float_range() {
    let q = BigInt::one() << 1500;
    let a = &q / 3;
    let b: BigInt = &a + 2;
    let x = matrix(
        vec![
            vec![100.into(), 0.into(), a],
            vec![0.into(), 100.into(), -b],
            vec![0.into(), 0.into(), q],
        ],
        3,
    );
    let reduced = scaled_recombination_lll(&x, &BigInt::from(30_000), &BigInt::from(100)).unwrap();
    let rows = project(&reduced, 2).unwrap();
    assert_eq!(classes(&rows, 2), vec![vec![0, 1]]);
    // The surviving primitive incidence is (1,1), not a multiple of it.
    assert_eq!(rows, vec![vec![100.into(), 100.into()]]);
}

#[test]
fn fallback_subsets_stream_in_the_original_order() {
    assert_eq!(
        combinations(&[2, 5, 9], 2).collect::<Vec<_>>(),
        vec![vec![2, 5], vec![2, 9], vec![5, 9]]
    );
    assert_eq!(
        combinations(&[2, 5], 0).collect::<Vec<_>>(),
        vec![Vec::<usize>::new()]
    );
    assert_eq!(combinations(&[2], 2).count(), 0);
    let items: Vec<_> = (0..64).collect();
    // binomial(64,32) must never be materialized.
    assert_eq!(combinations(&items, 32).take(2).count(), 2);
}

#[test]
fn excessive_coefficient_height_is_inconclusive_not_a_factorization() {
    let mut f = vec![ZZ.one()];
    for i in 1..=12 {
        let lc: BigInt = (BigInt::one() << 4100) + i;
        f = dup_mul(&f, &[cz(lc), ZZ.one()], &ZZ);
    }
    let (p, fs) = modular(&f);
    assert_eq!(recombine(&f, &fs, p, 1).unwrap(), None);
}

#[test]
fn truncation_error_bound_includes_modulus_carries() {
    let q = BigInt::from(1009);
    let divisor = BigInt::from(17);
    let big_bound = BigInt::from(13);
    let residues: Vec<BigInt> = [1, 1008, 19, 990, 501, 508, 16, 993]
        .into_iter()
        .map(BigInt::from)
        .collect();
    let modulus = &q / &divisor;
    let mut checked = 0;
    for mask in 0..1usize << residues.len() {
        let mut sum = BigInt::zero();
        let mut truncated = BigInt::zero();
        for (i, t) in residues.iter().enumerate() {
            if mask & (1 << i) != 0 {
                sum += t;
                truncated += t / &divisor;
            }
        }
        let mut h = sum.mod_floor(&q);
        if 2 * &h > q {
            h -= &q;
        }
        if h.abs() > big_bound {
            continue;
        }
        let carry = (&sum - &h) / &q;
        let error = truncated - carry * &modulus;
        assert!(error.abs() <= BigInt::from(2 * residues.len() + 2));
        checked += 1;
    }
    assert!(checked > 10);
}

#[test]
fn unequal_incidence_classes_reconstruct_every_exact_factor() {
    let a = swinnerton(3);
    let b = crate::densetools::dup_shift(&swinnerton(4), &cz(1), &ZZ);
    let linear = vec![cz(2), cz(1)];
    let f = dup_mul(&dup_mul(&a, &b, &ZZ), &linear, &ZZ);
    let (p, fs) = modular(&f);
    let actual = recombine(&f, &fs, p, 1)
        .unwrap()
        .expect("mixed-degree split");
    assert_eq!(actual.len(), 3);
    assert!(actual.contains(&a) && actual.contains(&b) && actual.contains(&linear));
}

#[test]
fn trace_congruence_survives_negative_coefficients_and_quotient_exhaustion() {
    // An explicit factorization over Z gives an independent trace oracle:
    // g = x^4 - 11*x^3 + 9*x - 17, h = 13*x^2 - 6*x + 10,
    // g'*h = 52*x^5 - 453*x^4 + 238*x^3 - 213*x^2 - 54*x + 90.
    let g: Dup = [1, -11, 0, 9, -17].into_iter().map(cz).collect();
    let h: Dup = [13, -6, 10].into_iter().map(cz).collect();
    let f = dup_mul(&g, &h, &ZZ);
    let expected: [i32; 6] = [52, -453, 238, -213, -54, 90];
    for modulus in [8, 25, 343] {
        let q = BigInt::from(modulus);
        let g = dup_trunc(&g, &cz(q.clone()), &ZZ).unwrap();
        let mut trace = Trace::new(&g);
        for (j, value) in expected.into_iter().enumerate() {
            let observed = trace.next(&f, &q, &(&q >> 1), j);
            let doubled = &observed << 1u32;
            assert!(-&q < doubled && doubled <= q);
            assert!((observed - BigInt::from(value)).mod_floor(&q).is_zero());
        }
    }
}
