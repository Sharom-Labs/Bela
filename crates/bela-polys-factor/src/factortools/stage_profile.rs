pub(crate) use bela_polys::factor_profile::span;
use bela_polys::factor_profile::{profile_case, set_reference_division};

#[test]
fn final_lift_without_bezout_matches_full_lift() {
    use super::*;
    let p = 11;
    let modular: Vec<Dup> = (1..7).map(|c| vec![cz(1), cz(c)]).collect();
    let mut f = vec![cz(3)];
    for g in &modular {
        f = dup_mul(&f, g, &ZZ);
    }
    for l in [1, 2, 3, 4, 5, 8, 9, 16, 17, 64] {
        set_reference_division(true);
        let expected = dup_zz_hensel_lift(p, &f, &modular, l).unwrap();
        set_reference_division(false);
        let actual = dup_zz_hensel_lift(p, &f, &modular, l).unwrap();
        assert_eq!(actual, expected, "precision {l}");
    }
}

#[test]
#[ignore = "explicit three-run factorization stage diagnostic"]
fn factor_stages() {
    use super::*;
    let mut inputs = vec![];
    for n in [50, 100, 200] {
        let mut f = vec![ZZ.one()];
        if n == 200 {
            for k in 1..14 {
                let mut g = vec![ZZ.zero(); 2 * k + 1];
                g[0] = ZZ.one();
                g[2 * k - 1] = cz(-BigInt::from(k));
                g[2 * k] = ZZ.one();
                f = dup_mul(&f, &g, &ZZ);
            }
            let mut g = vec![ZZ.zero(); 19];
            g[0] = ZZ.one();
            g[17] = ZZ.one();
            g[18] = cz(11);
            f = dup_mul(&f, &g, &ZZ);
        } else if n == 100 {
            for k in 1..14 {
                let mut g = vec![ZZ.zero(); k + 1];
                g[0] = ZZ.one();
                g[k] = cz(2 * k + 1);
                f = dup_mul(&f, &g, &ZZ);
            }
            let mut g = vec![ZZ.zero(); 10];
            g[0] = ZZ.one();
            g[9] = cz(-7);
            f = dup_mul(&f, &g, &ZZ);
        } else {
            for k in 1..10 {
                let mut g = vec![ZZ.zero(); k + 1];
                g[0] = ZZ.one();
                g[k] = cz(k);
                f = dup_mul(&f, &g, &ZZ);
            }
            let mut g = vec![ZZ.zero(); 6];
            g[0] = ZZ.one();
            g[5] = cz(11);
            f = dup_mul(&f, &g, &ZZ);
        }
        assert_eq!(dup_degree(&f), n);
        inputs.push((n, f));
    }
    for (n, f) in inputs {
        profile_case(&n.to_string(), || dup_zz_factor(&f).unwrap());
    }
    let poly = |terms: &[(Vec<usize>, i32)]| {
        dmp_from_dict(
            &terms
                .iter()
                .map(|(m, c)| (m.clone(), cz(*c)))
                .collect::<Vec<_>>(),
            1,
            &ZZ,
        )
    };
    let a = poly(&[(vec![2, 0], 1), (vec![0, 1], 1), (vec![0, 0], 1)]);
    let b = poly(&[(vec![1, 1], 1), (vec![0, 0], -2)]);
    let c = poly(&[(vec![1, 0], 1), (vec![0, 2], 1), (vec![0, 0], -3)]);
    let f = dmp_mul(
        &dmp_mul(&dmp_pow(&a, 4, 1, &ZZ), &dmp_pow(&b, 4, 1, &ZZ), 1, &ZZ),
        &c,
        1,
        &ZZ,
    );
    profile_case("dense_bivariate4", || dmp_zz_factor(&f, 1).unwrap());
}
