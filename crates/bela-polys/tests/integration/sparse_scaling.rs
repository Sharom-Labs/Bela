//! Sparse GCD certificates, including unlucky specializations.
use bela_polys::domain::{Coef, Dom};
use bela_polys::euclidtools::dmp_inner_gcd;
use bela_polys::rings::{Gen, PolyRing, SPoly};

fn next(seed: &mut u64) -> i64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 9) as i64 - 4
}

#[test]
fn seeded_sparse_affine_cofactors() {
    let mut seed = 0x51a7_e004_u64;
    for case in 0..80 {
        let n = 3 + case % 5;
        let k = if case % 2 == 0 { Dom::ZZ } else { Dom::QQ };
        let r = PolyRing::new(
            (0..n).map(|i| Gen::named(&format!("v{i}"))).collect(),
            k.clone(),
        );
        let xs: Vec<_> = (0..n).map(|i| SPoly::generator(&r, i)).collect();
        let mut h = SPoly::one(&r);
        let mut a = SPoly::ground(&r, k.from_int(next(&mut seed)));
        let mut b = SPoly::ground(&r, k.from_int(next(&mut seed)));
        for i in 0..n {
            h = h.add(
                &xs[i]
                    .mul(&xs[(i + 1) % n])
                    .mul_ground(&k.from_int(next(&mut seed))),
            );
            a = a.add(&xs[i].mul_ground(&k.from_int(next(&mut seed))));
            b = b.add(&xs[i].mul_ground(&k.from_int(next(&mut seed))));
        }
        // Distinct independent leading variables guarantee coprimality.
        a = a.coeff_wrt(0, 0).add(&xs[0]);
        b = b.coeff_wrt(0, 0).coeff_wrt(1, 0).add(&xs[1]);
        let f = h.mul(&a).mul_ground(&k.from_int(-6));
        let g = h.mul(&b).mul_ground(&k.from_int(9));
        let (d, fa, gb) = dmp_inner_gcd(&f.to_dense(), &g.to_dense(), n - 1, &k).unwrap();
        let d = SPoly::from_dense(&r, &d);
        assert_eq!(d.mul(&SPoly::from_dense(&r, &fa)), f, "case {case}");
        assert_eq!(d.mul(&SPoly::from_dense(&r, &gb)), g, "case {case}");
        let expected = if k == Dom::QQ {
            h.monic().unwrap()
        } else {
            let h = if h.lc().as_int() < &0.into() {
                h.neg()
            } else {
                h
            };
            h.mul_ground(&k.from_int(3))
        };
        assert_eq!(d, expected, "case {case}");
    }
}

#[test]
fn sparse_gcd_degree_drop_and_false_images() {
    let r = PolyRing::new(
        (0..4).map(|i| Gen::named(&format!("x{i}"))).collect(),
        Dom::ZZ,
    );
    let xs: Vec<_> = (0..4).map(|i| SPoly::generator(&r, i)).collect();
    let one = SPoly::one(&r);
    // The first direction is [1,4,7,10]. These factors vanish, become
    // constant, or coincide on it. None may certify an incorrect gcd.
    let bad = xs[1].sub(&xs[0].mul_ground(&Coef::int(4)));
    let h = bad.square().add(&one);
    let cases = [
        (h.mul(&bad), h.mul(&xs[2].add(&one)), h.clone()),
        (h.mul(&bad.add(&one)), h.mul(&xs[0].add(&one)), h.clone()),
        (h.mul(&bad), h.mul(&bad).mul(&xs[3].add(&one)), h.mul(&bad)),
        (
            h.mul(&xs[0].add(&one).square()),
            h.mul(&xs[1].add(&one).square()),
            h.clone(),
        ),
        (SPoly::zero(&r), h.clone(), h.clone()),
    ];
    for (f, g, expected) in cases {
        let (d, a, b) = dmp_inner_gcd(&f.to_dense(), &g.to_dense(), 3, &Dom::ZZ).unwrap();
        let d = SPoly::from_dense(&r, &d);
        let expected = if expected.lc().as_int() < &0.into() {
            expected.neg()
        } else {
            expected
        };
        assert_eq!(d, expected);
        assert_eq!(d.mul(&SPoly::from_dense(&r, &a)), f);
        assert_eq!(d.mul(&SPoly::from_dense(&r, &b)), g);
    }
}
