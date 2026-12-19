use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;

use super::*;
use crate::densearith::dup_mul;
use crate::densebasic::dup_strip;
use crate::euclidtools::{dup_ff_prs_gcd, dup_inner_gcd};

/// A field over `ground` with `n` parameters `a`, `b`, ...
fn field(n: usize, ground: Dom) -> (Dom, Arc<PolyRing>) {
    let symbols = ["a", "b", "c"][..n].iter().map(|s| Gen::named(s)).collect();
    let ring = PolyRing::new(symbols, ground);
    (Dom::Frac(ring.clone()), ring)
}

/// A polynomial in the parameters from `(exponents, numerator)` terms;
/// over `QQ` each coefficient is divided by 3.
fn param_poly(ring: &Arc<PolyRing>, terms: &[(Vec<usize>, i64)]) -> SPoly {
    SPoly::from_terms(
        ring,
        terms.iter().map(|(m, c)| {
            let c = match ring.dom {
                Dom::QQ => Coef::Rat(BigRational::new(BigInt::from(*c), BigInt::from(3))),
                _ => Coef::Int(BigInt::from(*c)),
            };
            (m[..ring.ngens()].to_vec(), c)
        }),
    )
}

type Terms = Vec<(Vec<usize>, i64)>;

fn terms() -> impl Strategy<Value = Terms> {
    prop::collection::vec((prop::collection::vec(0usize..3, 3), -4i64..=4), 0..4)
}

/// A dense polynomial over the field from coefficient numerators and
/// denominators (a zero denominator stands for 1).
fn dense(ring: &Arc<PolyRing>, coeffs: &[(Terms, Terms)]) -> Vec<Coef> {
    let c = coeffs
        .iter()
        .map(|(n, d)| {
            let d = param_poly(ring, d);
            let d = if d.is_zero() { SPoly::one(ring) } else { d };
            Coef::Frac(Arc::new(SFrac::new(param_poly(ring, n), d).unwrap()))
        })
        .collect::<Vec<_>>();
    dup_strip(c)
}

fn poly(max_len: usize) -> impl Strategy<Value = Vec<(Terms, Terms)>> {
    prop::collection::vec((terms(), terms()), 0..=max_len)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// The fraction-free gcd agrees exactly with the field's subresultant
    /// PRS: zero inputs, unit and nontrivial gcds, over one or two
    /// parameters and over ZZ or QQ.
    #[test]
    fn agrees_with_prs(
        n in 1usize..=2,
        rational in any::<bool>(),
        h in poly(4),
        p in poly(4),
        q in poly(4),
    ) {
        let (k, ring) = field(n, if rational { Dom::QQ } else { Dom::ZZ });
        let h = dense(&ring, &h);
        let f = dup_mul(&h, &dense(&ring, &p), &k);
        let g = dup_mul(&h, &dense(&ring, &q), &k);
        prop_assert_eq!(dup_inner_gcd(&f, &g, &k).unwrap(), dup_ff_prs_gcd(&f, &g, &k).unwrap());
    }
}

/// A polynomial shaped like Wester W23's `log_to_real` resultant over
/// `ZZ(a, b)` (`u**4` times a polynomial in `u**2`): its gcd with its
/// derivative is `u**3` times the repeated factor.
#[test]
fn w23_resultant_gcd() {
    let (k, ring) = field(2, Dom::ZZ);
    // Polynomials in a and b from (coefficient, a exponent, b exponent).
    let poly = |terms: &[(i64, usize, usize)]| {
        SPoly::from_terms(
            &ring,
            terms
                .iter()
                .map(|&(c, i, j)| (vec![i, j], Coef::Int(BigInt::from(c)))),
        )
    };
    let frac = |p: SPoly| Coef::Frac(Arc::new(SFrac::new(p, SPoly::one(&ring)).unwrap()));
    let zero = frac(SPoly::zero(&ring));
    // (u**2*(a - b)**2 + 1)**3 * u**4 * a*b, a cube times a square.
    let a_minus_b_sq = poly(&[(1, 2, 0), (-2, 1, 1), (1, 0, 2)]);
    let base = vec![frac(a_minus_b_sq), zero.clone(), frac(SPoly::one(&ring))];
    let cube = dup_mul(&dup_mul(&base, &base, &k), &base, &k);
    let mut f = dup_mul(&cube, &[frac(poly(&[(1, 1, 1)]))], &k);
    f.extend(vec![zero; 4]);
    let df = crate::densetools::dup_diff(&f, 1, &k);
    let (h, cff, cfg) = dup_inner_gcd(&f, &df, &k).unwrap();
    assert_eq!(crate::densebasic::dup_degree(&h), 7);
    assert_eq!((h, cff, cfg), dup_ff_prs_gcd(&f, &df, &k).unwrap());
}
