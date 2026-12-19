use crate::densearith::dmp_mul;
use crate::densebasic::Dmp;
use crate::domain::{Coef, Dom};
use crate::factortools::dmp_factor_list;

#[test]
#[ignore = "slow: degree-133 integer factorization"]
fn wide_norm_products_return_both_irreducible_factors() {
    let k = &Dom::ZZ;
    // Minimal polynomial of sqrt(2) + ... + sqrt(17), formed by
    // successive norms. The 128 independent sign choices are distinct.
    let norm = Dmp::L(
        include_str!("../../tests/data/swinnerton_dyer_degree_128.txt")
            .lines()
            .map(|line| Coef::Int(line.parse().unwrap()))
            .collect(),
    );
    for constant in [3, -3] {
        // The second factor is irreducible by Eisenstein at 3. Comparing
        // the whole list also checks that the large factor is not split.
        let small = Dmp::L(
            [1, 0, 0, 0, 6, constant]
                .into_iter()
                .map(|n| Coef::Int(n.into()))
                .collect(),
        );
        let f = dmp_mul(&norm, &small, 0, k);
        let expected = (k.one(), vec![(small, 1), (norm.clone(), 1)]);
        let factor = || dmp_factor_list(&f, 0, k).unwrap();
        #[cfg(all(
            feature = "flint",
            not(any(target_family = "wasm", target_os = "none", target_os = "uefi"))
        ))]
        let actual = bela_polys::integer_backend::with_rust(factor);
        #[cfg(not(all(
            feature = "flint",
            not(any(target_family = "wasm", target_os = "none", target_os = "uefi"))
        )))]
        let actual = factor();
        assert_eq!(actual, expected);
        #[cfg(all(
            feature = "flint",
            not(any(target_family = "wasm", target_os = "none", target_os = "uefi"))
        ))]
        assert_eq!(
            super::tests::flint_factor(super::IntegerPoly::Uni(f.leaf())).unwrap(),
            expected
        );
    }
}
