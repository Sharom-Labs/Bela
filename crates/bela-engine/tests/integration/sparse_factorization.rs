//! Sparse factorization preserves linear content and multiplicities.
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::{Gen, PolyRing, SPoly};
use bela_polys_factor::factortools::dmp_zz_factor;

fn next(seed: &mut u64) -> i64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % 9) as i64 - 4
}

#[test]
fn sparse_linear_content_any_generator_and_multiplicities() {
    let mut seed = 0xa116_e004;
    for case in 0..40 {
        let n = 3 + case % 4;
        let r = PolyRing::new(
            (0..n).map(|i| Gen::named(&format!("x{i}"))).collect(),
            Dom::ZZ,
        );
        let xs: Vec<_> = (0..n).map(|i| SPoly::generator(&r, i)).collect();
        let mut f = SPoly::ground(&r, Coef::int(-12));
        for i in 0..n - 1 {
            let a = (i + case) % n;
            let b = (i + case + 1) % n;
            let linear = xs[a]
                .mul_ground(&Coef::int(2))
                .add(&xs[b].mul_ground(&Coef::int(3)))
                .add(&SPoly::ground(&r, Coef::int(next(&mut seed))));
            f = f.mul(&linear);
        }
        let (c, factors) = dmp_zz_factor(&f.to_dense(), n - 1).unwrap();
        let mut product = SPoly::ground(&r, c);
        for (factor, multiplicity) in factors {
            let factor = SPoly::from_dense(&r, &factor);
            assert_eq!(
                factor.terms.keys().map(|m| m.iter().sum::<usize>()).max(),
                Some(1)
            );
            product = product.mul(&factor.pow(multiplicity));
        }
        assert_eq!(product, f, "case {case}");
    }
    // The sole degree-one variable is last, and the content has a repeated
    // irreducible nonlinear factor. Its multiplicity must survive recursion.
    let r = PolyRing::new(["x", "y", "z"].map(Gen::named).to_vec(), Dom::ZZ);
    let x = SPoly::generator(&r, 0);
    let y = SPoly::generator(&r, 1);
    let z = SPoly::generator(&r, 2);
    let h = x.square().add(&y.square()).add(&SPoly::one(&r));
    let linear = z.add(&x.square()).add(&y);
    let f = h.square().mul(&linear);
    let (_, factors) = dmp_zz_factor(&f.to_dense(), 2).unwrap();
    assert!(
        factors
            .iter()
            .any(|(p, m)| *m == 2 && SPoly::from_dense(&r, p) == h)
    );
    assert!(
        factors
            .iter()
            .any(|(p, m)| *m == 1 && SPoly::from_dense(&r, p) == linear)
    );
}
