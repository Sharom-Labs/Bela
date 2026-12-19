use super::IntegerPoly;
use crate::densearith::{dmp_mul, dmp_neg, dmp_pow};
use crate::densebasic::{Dmp, dmp_convert, dmp_from_dict, dmp_ground, dmp_ground_lc};
use crate::domain::{Coef, Dom};
use crate::factortools::{dmp_factor_list, sort_dmp_factors};
use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;
use bela_polys::integer_backend::{FlintFactorization, try_flint_factor, with_rust as rust};

pub(super) fn flint_factor(f: IntegerPoly<'_>) -> Option<FlintFactorization> {
    try_flint_factor(f).map(|(c, mut fs)| {
        sort_dmp_factors(&mut fs);
        (c, fs)
    })
}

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

proptest! {
    #![proptest_config(config())]

    #[test]
    fn fractional_step_hensel_recovers_nonmonic_integer_factors(
        coefficients in prop::collection::vec(-6i16..7, 8),
        height in 1u32..96,
    ) {
        let k = &Dom::ZZ;
        // Exact reference factors: nonmonic primitive polynomials
        // satisfying Eisenstein at 2 and 3, with independent signed tails.
        let poly = |lead: i16, p: i16, shift: u32, tail: &[i16]| {
            Dmp::L(std::iter::once(Coef::Int(lead.into()))
                .chain(tail.iter().map(|&c| Coef::Int(BigInt::from(p*c) << shift)))
                .chain(std::iter::once(Coef::Int(p.into())))
                .collect())
        };
        let a = poly(5, 2, height, &coefficients[..3]);
        let b = poly(7, 3, height / 2, &coefficients[3..]);
        let f = dmp_mul(&a, &b, 0, k);
        let expected = (k.one(), vec![(a, 1), (b, 1)]);
        prop_assert_eq!(rust(|| dmp_factor_list(&f, 0, k)).unwrap(), expected.clone());
        prop_assert_eq!(flint_factor(input(&f, 0)).unwrap(), expected);
    }
}

#[test]
fn factorization_preserves_the_linear_split_unit() {
    let u = 2;
    let k = &Dom::ZZ;
    let z = sample(u, &[(0, 0, 1, 1)], 0);
    let a = sample(u, &[(1, 1, 0, 5), (0, 0, 0, 1)], 78);
    let b = sample(u, &[(1, 1, 0, -1), (0, 0, 0, 5), (0, 0, 1, 1)], 0);
    let product = dmp_mul(&z, &dmp_mul(&a, &b, u, k), u, k);
    let f = dmp_neg(&product, u, k);
    assert_eq!(
        dmp_factor_list(&f, u, k).unwrap(),
        (Coef::Int((-1).into()), vec![(z, 1), (b, 1), (a, 1)])
    );
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn factorization_preserves_content_multiplicity_and_order(
        u in 0usize..3, a in terms(), b in terms(), copies in 1usize..3,
        content in -5i16..6, shift in prop_oneof![Just(0), Just(78u32)], denominator in 1u32..8,
    ) {
        let k = &Dom::ZZ;
        let a = sample(u, &a, shift);
        let b = sample(u, &b, 0);
        let product = dmp_mul(&dmp_pow(&a, copies, u, k), &b, u, k);
        let f = dmp_mul(&dmp_ground(&Coef::Int(content.into()), u), &product, u, k);
        let foreign = flint_factor(input(&f, u)).expect("FLINT handles the generated inputs");
        let (c, factors) = dmp_factor_list(&f, u, k).unwrap();
        let (mut unit, mut expected) = rust(|| dmp_factor_list(&f, u, k)).unwrap();
        prop_assert_eq!((&c, &factors), (&unit, &expected));
        for (p, m) in &mut expected {
            if k.is_negative(&dmp_ground_lc(p, u, k)) {
                *p = dmp_neg(p, u, k);
                if *m % 2 == 1 {
                    unit = k.neg(&unit);
                }
            }
        }
        sort_dmp_factors(&mut expected);
        prop_assert_eq!(foreign, (unit, expected));
        let restored = factors.into_iter().fold(dmp_ground(&c, u), |p, (f, m)| {
            dmp_mul(&p, &dmp_pow(&f, m, u, k), u, k)
        });
        prop_assert_eq!(restored, f.clone());
        let q = as_rational(&f, denominator, u);
        prop_assert_eq!(dmp_factor_list(&q, u, &Dom::QQ).unwrap(), rust(|| dmp_factor_list(&q, u, &Dom::QQ)).unwrap());
    }

    #[test]
    fn low_precision_factorization_matches_eisenstein_references(
        a_coeff in -7i16..8, b_coeff in -7i16..8, shift in 0u32..71,
    ) {
        let k = &Dom::ZZ;
        // Stored irreducible forms: x^8 + A*x^3 + 2 and x^10 + B*x^4 + 3.
        // Eisenstein at 2 and 3 respectively, including wide coefficients.
        let a = sample(0, &[(8, 0, 0, 1), (3, 0, 0, 2*a_coeff), (0, 0, 0, 2)], 0);
        let mut b = sample(0, &[(10, 0, 0, 1), (0, 0, 0, 3)], 0).into_leaf();
        b[6] = Coef::Int(BigInt::from(3*b_coeff) << shift);
        let b = Dmp::L(b);
        let f = dmp_mul(&a, &b, 0, k);
        let expected = (k.one(), vec![(a, 1), (b, 1)]);
        let actual = rust(|| dmp_factor_list(&f, 0, k)).unwrap();
        prop_assert_eq!(&actual, &expected);
        prop_assert_eq!(flint_factor(input(&f, 0)).unwrap(), expected);
    }


}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn dense_small_prime_factorization_matches_stored_factor_forms(
        a in prop::collection::vec(-8i16..9, 14),
        b in prop::collection::vec(-8i16..9, 15),
    ) {
        let k = &Dom::ZZ;
        // Monic dense factors are Eisenstein at 2 and 3; their mod-2 and
        // mod-3 reductions can be unusable, so exercise later primes too.
        let eisenstein = |cs: Vec<i16>, p| Dmp::L(
            std::iter::once(k.one())
                .chain(cs.into_iter().map(|c| Coef::Int(BigInt::from(p * c))))
                .chain(std::iter::once(Coef::Int(BigInt::from(p))))
                .collect()
        );
        let (a, b) = (eisenstein(a, 2), eisenstein(b, 3));
        let f = dmp_mul(&a, &b, 0, k);
        let expected = (k.one(), vec![(a, 1), (b, 1)]);
        prop_assert_eq!(rust(|| dmp_factor_list(&f, 0, k)).unwrap(), expected.clone());
        prop_assert_eq!(flint_factor(input(&f, 0)).unwrap(), expected);
    }
}
