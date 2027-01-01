use super::{by_values, coprime, qq_i_prs_gcd};
use crate::densearith::dmp_mul;
use crate::densebasic::{Dmp, dmp_degree, dmp_degree_list, dmp_from_dict};
use crate::domain::{Coef, Dom};
use crate::euclidtools::dmp_ff_prs_gcd;
use num_bigint::BigInt;
use num_rational::BigRational;
use proptest::prelude::*;

type Raw = Vec<([usize; 2], [i64; 3])>;

/// A bivariate (or, for `u == 0`, univariate) polynomial over `QQ_I`
/// with coefficients `(a + b*I) / c`.
fn poly(raw: &Raw, u: usize) -> Dmp {
    let terms: Vec<(Vec<usize>, Coef)> = raw
        .iter()
        .filter(|(_, [a, b, _])| *a != 0 || *b != 0)
        .map(|(m, [a, b, c])| {
            let q = |n: i64| BigRational::new(BigInt::from(n), BigInt::from(*c));
            (m[..=u].to_vec(), Coef::GRat(Box::new((q(*a), q(*b)))))
        })
        .collect();
    dmp_from_dict(&terms, u, &Dom::QQ_I)
}

fn raw() -> impl Strategy<Value = Raw> {
    prop::collection::vec(
        ([0usize..3, 0usize..3], [-3i64..4, -3i64..4, 1i64..4]),
        1..4,
    )
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// The fraction-free gcd over `QQ_I` and its cofactors are the
    /// subresultant PRS results over `QQ_I`, also with a forced common
    /// factor.
    #[test]
    fn qq_i_gcd_equals_field_prs_gcd(
        a in raw(), b in raw(), common in raw(), u in 0usize..2,
    ) {
        let h = poly(&common, u);
        let (f, g) = (dmp_mul(&poly(&a, u), &h, u, &Dom::QQ_I), dmp_mul(&poly(&b, u), &h, u, &Dom::QQ_I));
        // the trivial cases (a zero or main-variable-constant input) are
        // decided before either PRS runs
        prop_assume!(dmp_degree(&f, u) > 0 && dmp_degree(&g, u) > 0);
        let field = dmp_ff_prs_gcd(&f, &g, u, &Dom::QQ_I).unwrap();
        prop_assert_eq!(qq_i_prs_gcd(&f, &g, u).unwrap(), field);
    }
    /// A common factor is never missed.
    #[test]
    fn no_values_hide_a_common_factor(a in raw(), b in raw(), common in raw()) {
        let u = 1;
        let h = poly(&common, u);
        prop_assume!(dmp_degree_list(&h, u).iter().any(|d| *d > 0));
        let (f, g) = (poly(&a, u), poly(&b, u));
        let degrees = |f: &Dmp| dmp_degree_list(f, u);
        prop_assume!(degrees(&f)[0] >= 0 && degrees(&g)[0] >= 0);
        let (f, g) = (dmp_mul(&f, &h, u, &Dom::QQ_I), dmp_mul(&g, &h, u, &Dom::QQ_I));
        prop_assert!(!by_values(&f, &g, u, &degrees(&f), &degrees(&g)));
    }
}

/// `x_0 + ... + x_7 + n*I`: too many monomials for one image in t.
#[test]
fn many_generators_are_coprime_by_values() {
    let u = 7;
    let sum = |n: i64| {
        let coefficient = |re: i64, im: i64| {
            let q = |n: i64| BigRational::from(BigInt::from(n));
            Coef::GRat(Box::new((q(re), q(im))))
        };
        let mut terms = vec![(vec![0; u + 1], coefficient(0, n))];
        for k in 0..=u {
            let mut monomial = vec![0; u + 1];
            monomial[k] = 1;
            terms.push((monomial, coefficient(1, 0)));
        }
        dmp_from_dict(&terms, u, &Dom::QQ_I)
    };
    let square = |f: &Dmp| dmp_mul(f, f, u, &Dom::QQ_I);
    assert!(coprime(&square(&sum(1)), &square(&sum(2)), u));
    let shared = dmp_mul(&sum(1), &sum(2), u, &Dom::QQ_I);
    assert!(!coprime(&square(&sum(1)), &shared, u));
}
