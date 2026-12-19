use super::*;
use crate::ring_series::{basic, inverse};
use bela_polys::domain::Dom;
use bela_polys::rings::NamedGen;

#[test]
fn ordinary_negative_power_keeps_native_integer_storage() {
    crate::test_support::install_subsystems();
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], Dom::QQ);
    let x = PolynomialSeries::from(SPoly::generator(&ring, 0));
    let p = x.add(&x.pow(2));
    let a = basic::rs_pow(&p, -2, 0, Q::from_integer(3)).unwrap();
    let b = inverse::rs_series_inversion(&p.pow(2), 0, Q::from_integer(3)).unwrap();
    assert_eq!(a, b);
    let expected = x
        .from_qterms(
            [(2, 5), (1, -4), (0, 3), (-1, -2), (-2, 1)]
                .into_iter()
                .map(|(e, c)| (vec![Q::from_integer(e)], ring.dom.from_int(c)))
                .collect(),
        )
        .unwrap();
    assert_eq!(a, expected);
    assert!(matches!(a, PolynomialSeries::Signed(_)));
    let shifted = basic::mul_xin(&a, 0, Q::from_integer(2)).unwrap();
    assert!(matches!(shifted, PolynomialSeries::Small(_)));
}

#[test]
fn wide_exponents_have_a_fallible_rational_series_boundary() {
    crate::test_support::install_subsystems();
    let ring = PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], Dom::QQ);
    let huge = BigInt::from(1) << 128usize;
    for exponent in [huge.clone(), -huge] {
        let p = PolynomialSeries::Signed(BigPoly::from_terms(
            &ring,
            [(vec![exponent.clone()], ring.dom.one())],
        ));
        assert!(p.qterms().is_err());
        let cut = p.trunc(0, Q::from_integer(3)).unwrap();
        if exponent > BigInt::from(0) {
            assert!(cut.is_zero());
        } else {
            assert_eq!(cut, p);
        }
    }
}
