use super::qq_i_prs_gcd;
use crate::densearith::dmp_mul;
use crate::densebasic::{Dmp, dmp_degree, dmp_from_dict};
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
}
