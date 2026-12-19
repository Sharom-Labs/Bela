use crate::densebasic::{Dmp, dmp_from_dict, dmp_to_dict};
use crate::domain::{Coef, Dom};
use crate::factortools::{dmp_factor_list, dup_zz_factor};
use num_bigint::BigInt;
use num_traits::Zero;

fn bivariate(terms: &[([usize; 2], i64)]) -> Dmp {
    let data = terms
        .iter()
        .map(|(m, c)| (m.to_vec(), Coef::int(*c)))
        .collect::<Vec<_>>();
    dmp_from_dict(&data, 1, &Dom::ZZ)
}

#[test]
fn homogeneous_unit_binomials_preserve_signed_content_and_factor_order() {
    let x6_minus_y6 = bivariate(&[([6, 0], -3), ([0, 6], 3)]);
    let (content, factors) = dmp_factor_list(&x6_minus_y6, 1, &Dom::ZZ).unwrap();
    assert_eq!(content, Coef::int(-3));
    let expected = [
        bivariate(&[([1, 0], 1), ([0, 1], -1)]),
        bivariate(&[([1, 0], 1), ([0, 1], 1)]),
        bivariate(&[([2, 0], 1), ([1, 1], -1), ([0, 2], 1)]),
        bivariate(&[([2, 0], 1), ([1, 1], 1), ([0, 2], 1)]),
    ];
    assert_eq!(
        factors,
        expected.into_iter().map(|p| (p, 1)).collect::<Vec<_>>()
    );

    let x6_plus_y6 = bivariate(&[([6, 0], 1), ([0, 6], 1)]);
    let expected = [
        bivariate(&[([2, 0], 1), ([0, 2], 1)]),
        bivariate(&[([4, 0], 1), ([2, 2], -1), ([0, 4], 1)]),
    ];
    let (content, factors) = dmp_factor_list(&x6_plus_y6, 1, &Dom::ZZ).unwrap();
    assert_eq!(content, Coef::int(1));
    assert_eq!(
        factors,
        expected.into_iter().map(|p| (p, 1)).collect::<Vec<_>>()
    );
}

#[test]
fn degree_120_difference_of_powers_factors_completely() {
    let f = bivariate(&[([120, 0], 1), ([0, 120], -1)]);
    let (content, factors) = dmp_factor_list(&f, 1, &Dom::ZZ).unwrap();
    assert_eq!(content, Coef::int(1));
    // Totients of the divisors of 120, in nondecreasing degree order.
    let degrees = [1, 1, 2, 2, 2, 4, 4, 4, 4, 8, 8, 8, 8, 16, 16, 32];
    assert_eq!(factors.len(), degrees.len());
    let mut product = vec![BigInt::from(1)];
    for ((p, multiplicity), d) in factors.into_iter().zip(degrees) {
        assert_eq!(multiplicity, 1);
        let terms = dmp_to_dict(&p, 1);
        assert!(terms.iter().all(|(m, _)| m[0] + m[1] == d));
        // Multiply the dehomogenizations independently. Homogeneity plus
        // the total degree makes the dehomogenization unique.
        let mut next = vec![BigInt::zero(); product.len() + d];
        for (m, coef) in terms {
            for (i, c) in product.iter().enumerate() {
                next[i + m[0]] += c * coef.as_int();
            }
        }
        product = next;
    }
    assert_eq!(product.len(), 121);
    assert_eq!(product[0], BigInt::from(-1));
    assert!(product[1..120].iter().all(BigInt::is_zero));
    assert_eq!(product[120], BigInt::from(1));
}

#[test]
fn large_cyclotomic_binomial_preserves_degree_and_signed_content() {
    let mut f = vec![Coef::int(0); 721];
    f[0] = Coef::int(-3);
    f[720] = Coef::int(3);
    let (content, factors) = dup_zz_factor(&f).unwrap();
    assert_eq!(content, Coef::int(-3));
    assert_eq!(factors.len(), 30);
    assert!(factors.iter().all(|(p, m)| p[0] == Coef::int(1) && *m == 1));
    assert_eq!(factors.iter().map(|(p, _)| p.len() - 1).sum::<usize>(), 720);
}
