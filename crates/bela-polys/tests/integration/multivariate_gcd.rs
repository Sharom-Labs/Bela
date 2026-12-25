use bela_polys::densearith::dmp_mul;
use bela_polys::densebasic::{Dmp, dmp_from_dict};
use bela_polys::domain::{Coef, Dom};
use bela_polys::euclidtools::{dmp_gcd, dmp_inner_gcd, dmp_rr_prs_gcd, dmp_zz_heu_gcd};
use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;

type Raw = Vec<([usize; 3], i64)>;

/// A polynomial over `k` (`ZZ` or `QQ`) in `u + 1` variables whose
/// exponents in each variable are multiples of `step`, so the gcd deflates
/// it.
fn poly_in(raw: &Raw, u: usize, step: &[usize; 3], k: &Dom) -> Dmp {
    let terms: Vec<(Vec<usize>, Coef)> = raw
        .iter()
        .filter(|(_, c)| *c != 0)
        .map(|(m, c)| {
            let monom = (0..=u).map(|i| m[i] * step[i]).collect();
            let c = BigInt::from(*c);
            let c = if *k == Dom::ZZ {
                Coef::Int(c)
            } else {
                Coef::Rat(BigRational::from_integer(c))
            };
            (monom, c)
        })
        .collect();
    dmp_from_dict(&terms, u, k)
}

fn raw() -> impl Strategy<Value = Raw> {
    prop::collection::vec(([0usize..3, 0usize..3, 0usize..3], -3i64..4), 1..4)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// The gcd alone is the gcd of the gcd-and-cofactors computation, over
    /// `ZZ` and `QQ`, for inputs that deflate in some variables and not in
    /// others.
    #[test]
    fn gcd_equals_inner_gcd(
        a in raw(), b in raw(), common in raw(), u in 1usize..3,
        step in [1usize..4, 1usize..4, 1usize..4], over_zz in any::<bool>(),
    ) {
        let k = if over_zz { Dom::ZZ } else { Dom::QQ };
        let h = poly_in(&common, u, &step, &k);
        let f = dmp_mul(&poly_in(&a, u, &step, &k), &h, u, &k);
        let g = dmp_mul(&poly_in(&b, u, &step, &k), &h, u, &k);
        prop_assert_eq!(dmp_gcd(&f, &g, u, &k).unwrap(), dmp_inner_gcd(&f, &g, u, &k).unwrap().0);
    }

    /// The heuristic gcd over `ZZ` and its cofactors are the subresultant
    /// PRS results, for coprime pairs (settled by the modular certificate)
    /// and pairs with a forced common factor alike.
    #[test]
    fn heuristic_gcd_equals_prs_gcd(
        a in raw(), b in raw(), common in raw(), u in 1usize..3, shared in any::<bool>(),
    ) {
        let (zz, step) = (&Dom::ZZ, &[1, 1, 1]);
        let (mut f, mut g) = (poly_in(&a, u, step, zz), poly_in(&b, u, step, zz));
        if shared {
            let h = poly_in(&common, u, step, zz);
            (f, g) = (dmp_mul(&f, &h, u, zz), dmp_mul(&g, &h, u, zz));
        }
        // the heuristic may give up (then callers use the PRS); it must
        // never disagree
        if let Ok(heuristic) = dmp_zz_heu_gcd(&f, &g, u, zz) {
            prop_assert_eq!(heuristic, dmp_rr_prs_gcd(&f, &g, u, zz).unwrap());
        }
    }
}
