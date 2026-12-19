use super::{GcdMode, IntegerPoly, flint::Flint, with_rust as rust};
use crate::densearith::{dmp_mul, dmp_neg};
use crate::densebasic::{Dmp, dmp_convert, dmp_from_dict, dmp_ground, dmp_ground_lc};
use crate::domain::{Coef, Dom};
use crate::euclidtools::{dmp_gcd, dmp_inner_gcd};
use crate::orderings::MonomialOrder;
use crate::rings::{Gen, PolyRing, SPoly};
use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let nightly = std::env::var_os("BELA_FLINT_NIGHTLY").is_some();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = if nightly { 1024 } else { 32 };
    }
    if !nightly && std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(0xF11A7);
    }
    config
}

fn sample(level: usize, terms: &[(usize, usize, usize, i16)], shift: u32) -> Dmp {
    use std::collections::BTreeMap;
    let mut coeffs = BTreeMap::<_, BigInt>::new();
    for &(x, y, z, c) in terms {
        let exps = [x, y, z][..=level].to_vec();
        *coeffs.entry(exps).or_default() += BigInt::from(c) << if x == 0 { shift } else { 0 };
    }
    let terms: Vec<_> = coeffs.into_iter().map(|(m, c)| (m, Coef::Int(c))).collect();
    dmp_from_dict(&terms, level, &Dom::ZZ)
}

fn terms() -> impl Strategy<Value = Vec<(usize, usize, usize, i16)>> {
    prop::collection::vec((0usize..3, 0usize..2, 0usize..2, -9i16..10), 0..6)
}

fn as_rational(p: &Dmp, denominator: u32, u: usize) -> Dmp {
    let factor = Coef::Rat(BigRational::new(1.into(), denominator.into()));
    let p = dmp_convert(p, u, &Dom::ZZ, &Dom::QQ);
    crate::densearith::dmp_mul_ground(&p, &factor, u, &Dom::QQ)
}

fn input(f: &Dmp, u: usize) -> IntegerPoly<'_> {
    if u == 0 {
        IntegerPoly::Uni(f.leaf())
    } else {
        IntegerPoly::Multi(f, u)
    }
}

#[test]
fn gcd_preserves_the_legacy_negative_associate() {
    let k = &Dom::ZZ;
    let h = sample(1, &[(1, 0, 0, -3), (0, 0, 0, -1)], 81);
    let x = sample(1, &[(1, 0, 0, 1)], 0);
    let f = dmp_mul(&x, &h, 1, k);
    let cofactors = dmp_inner_gcd(&f, &h, 1, k).unwrap();
    assert_eq!(cofactors, (h.clone(), x, dmp_ground(&k.one(), 1)));
    assert_eq!(dmp_gcd(&f, &h, 1, k).unwrap(), h);
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn gcd_and_cofactors_agree_and_reconstruct_the_inputs(
        u in 0usize..3, a in terms(), b in terms(), common in terms(),
        shift in prop_oneof![Just(0), Just(81u32)], da in 1u32..8, db in 1u32..8,
        order in prop_oneof![Just(MonomialOrder::Lex), Just(MonomialOrder::Grlex)],
    ) {
        let k = &Dom::ZZ;
        let shared = sample(u, &common, shift);
        let a = dmp_mul(&sample(u, &a, shift), &shared, u, k);
        let b = dmp_mul(&sample(u, &b, 0), &shared, u, k);
        let foreign = Flint::gcd_flint(input(&a, u), input(&b, u), GcdMode::Cofactors)
            .expect("FLINT handles the generated inputs");
        let expected = rust(|| dmp_inner_gcd(&a, &b, u, k)).unwrap();
        prop_assert_eq!(&expected, &dmp_inner_gcd(&a, &b, u, k).unwrap());
        prop_assert_eq!(&expected.0, &dmp_gcd(&a, &b, u, k).unwrap());
        let (h, f, g) = expected;
        let canonical = if k.is_negative(&dmp_ground_lc(&h, u, k)) {
            (dmp_neg(&h, u, k), dmp_neg(&f, u, k), dmp_neg(&g, u, k))
        } else { (h, f, g) };
        prop_assert_eq!(&foreign, &canonical);
        let (h, f, g) = foreign;
        prop_assert_eq!(dmp_mul(&h, &f, u, k), a.clone());
        prop_assert_eq!(dmp_mul(&h, &g, u, k), b.clone());
        let ring = PolyRing::with_order((0..=u).map(|i| Gen::named(&format!("x{i}"))).collect(), Dom::ZZ, order);
        let (s, t) = (SPoly::from_dense(&ring, &a), SPoly::from_dense(&ring, &b));
        let sparse = Flint::sparse_gcd_flint(&s, &t).expect("FLINT handles the generated sparse inputs");
        let expected = rust(|| s.cofactors(&t)).unwrap();
        prop_assert_eq!(&expected, &s.cofactors(&t).unwrap());
        let (h, f, g) = expected;
        let canonical = if k.is_negative(&h.lc()) { (h.neg(), f.neg(), g.neg()) } else { (h, f, g) };
        prop_assert_eq!(&sparse, &canonical);
        let a = as_rational(&a, da, u);
        let b = as_rational(&b, db, u);
        let k = &Dom::QQ;
        prop_assert_eq!(dmp_gcd(&a, &b, u, k).unwrap(), rust(|| dmp_gcd(&a, &b, u, k)).unwrap());
        prop_assert_eq!(dmp_inner_gcd(&a, &b, u, k).unwrap(), rust(|| dmp_inner_gcd(&a, &b, u, k)).unwrap());
    }
}
