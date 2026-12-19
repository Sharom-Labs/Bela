use super::*;
use bela_polys::rings::NamedGen;

fn ring() -> Arc<PolyRing> {
    PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], Dom::QQ)
}
#[test]
fn zero_polynomial_retains_ordinary_parent() {
    let ring = ring();
    let result = RsPoly(PuiseuxPoly::zero(&ring)).into_polynomial();
    assert!(Arc::ptr_eq(&result.ring, &ring));
    assert!(result.terms.is_empty());
    assert_eq!(result.ring.ngens(), 1);
}
#[test]
fn constant_uses_literal_zero_monomial() {
    let ring = ring();
    let result = RsPoly(PuiseuxPoly::ground(&ring, Dom::QQ.one())).into_polynomial();
    assert_eq!(result.terms[0].0, vec![SeriesExponent::Zero]);
    assert_eq!(result.terms[0].1, Dom::QQ.one());
}
#[test]
fn rational_and_negative_exponents_are_not_narrowed_to_sparse_integers() {
    let ring = ring();
    let poly = PuiseuxPoly::from_terms(
        &ring,
        vec![
            (vec![Q::new(1, 2)], Dom::QQ.one()),
            (vec![Q::from_integer(-1)], Dom::QQ.one()),
        ],
    );
    let result = RsPoly(poly).into_polynomial();
    assert!(
        matches!(&result.terms[0].0[0], SeriesExponent::Symbolic(Number::Rational(r))
            if r.numer().to_i64() == Some(1) && r.denom().to_i64() == Some(2))
    );
    assert!(
        matches!(&result.terms[1].0[0], SeriesExponent::Symbolic(Number::Integer(n))
            if n.to_i64() == Some(-1))
    );
}
