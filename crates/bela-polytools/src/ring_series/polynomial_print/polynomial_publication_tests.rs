use super::*;
use num_rational::BigRational as R;
use std::sync::Arc;
use bela_polys::rings::NamedGen;
struct Strings;
impl PolynomialStringHost for Strings {
    type Error = ();
    fn generator(&self, value: &Gen) -> Result<String, ()> {
        Ok(value.0.name())
    }
    fn coefficient(&self, _: &Dom, value: &Coef) -> Result<String, ()> {
        Ok(match value {
            Coef::Int(n) => n.to_string(),
            Coef::Rat(r) => r.to_string(),
            _ => panic!("unexpected coefficient"),
        })
    }
    fn coefficient_factor(&self, k: &Dom, value: &Coef) -> Result<String, ()> {
        self.coefficient(k, value)
    }
}
fn ring() -> Arc<PolyRing> {
    PolyRing::new(vec![Gen(Arc::new(NamedGen("x".into())))], Dom::QQ)
}
#[test]
fn rational_and_negative_powers_have_polynomial_parentheses() {
    let terms = vec![
        (vec![R::new(1.into(), 2.into())], Dom::QQ.one()),
        (vec![R::from_integer((-1).into())], Dom::QQ.one()),
    ];
    assert_eq!(
        sparse(&Strings, &ring(), terms, false).unwrap(),
        "x**(1/2) + x**(-1)"
    );
}
#[test]
fn polynomial_zero_and_descending_terms_do_not_use_puiseux_printing() {
    assert_eq!(
        sparse::<R, _>(&Strings, &ring(), vec![], true).unwrap(),
        "0"
    );
    let terms = vec![(vec![1usize], Dom::QQ.one()), (vec![0usize], Dom::QQ.one())];
    assert_eq!(sparse(&Strings, &ring(), terms, false).unwrap(), "x + 1");
}
