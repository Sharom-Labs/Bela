//! Functional decomposition `f = f_1(f_2(...f_n))` (`dup_decompose`),
//! including right components of degree 3 and more, which the SymPy
//! recurrence misses (T0452).
use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;
use bela_polys::densetools::{dup_compose, dup_decompose};
use bela_polys::domain::{Coef, Dom};

fn zz(cs: &[i64]) -> Vec<Coef> {
    cs.iter().map(|&c| Coef::Int(BigInt::from(c))).collect()
}

fn qq(cs: &[i64]) -> Vec<Coef> {
    cs.iter()
        .map(|&c| Coef::Rat(BigRational::from_integer(BigInt::from(c))))
        .collect()
}

/// `f_1(f_2(...f_n))`, the parts listed outermost first.
fn compose_all(parts: &[Vec<Coef>], k: &Dom) -> Vec<Coef> {
    let mut parts = parts.iter().rev();
    let mut f = parts.next().unwrap().clone();
    for g in parts {
        f = dup_compose(g, &f, k);
    }
    f
}

#[test]
fn cubic_right_component() {
    // x^9 - 6x^8 + ... + 24 = g(h), h = x^3 - 2x^2 - 2x, g = y^3 + 9y^2 + 25y + 24.
    let f = [1, -6, 6, 25, -48, -24, 89, -14, -50, 24];
    for (k, f, g, h) in [
        (Dom::ZZ, zz(&f), zz(&[1, 9, 25, 24]), zz(&[1, -2, -2, 0])),
        (Dom::QQ, qq(&f), qq(&[1, 9, 25, 24]), qq(&[1, -2, -2, 0])),
    ] {
        assert_eq!(dup_decompose(&f, &k).unwrap(), vec![g, h]);
    }
}

proptest! {
    #[test]
    fn decomposes_compositions(
        g in prop::collection::vec(-5i64..=5, 2..=4),
        h in prop::collection::vec(-5i64..=5, 2..=4),
        glc in prop::sample::select(vec![-3i64, -2, -1, 1, 2, 3]),
        hlc in prop::sample::select(vec![-5i64, -2, -1, 1, 2, 5]),
        field in any::<bool>(),
    ) {
        // Both polynomials have degree at least two and need not be monic.
        let g: Vec<i64> = std::iter::once(glc).chain(g).collect();
        let h: Vec<i64> = std::iter::once(hlc).chain(h).chain([0]).collect();
        let (k, g, h) = if field {
            (Dom::QQ, qq(&g), qq(&h))
        } else {
            (Dom::ZZ, zz(&g), zz(&h))
        };
        let f = dup_compose(&g, &h, &k);
        let parts = dup_decompose(&f, &k).unwrap();
        prop_assert!(parts.len() >= 2, "no decomposition found");
        prop_assert!(parts.iter().all(|p| p.len() >= 3));
        prop_assert_eq!(compose_all(&parts, &k), f);
    }
}
