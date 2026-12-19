use super::*;
use crate::expr::Context;

#[test]
fn wide_exponents_and_rational_content() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let n: BigInt = (BigInt::one() << 64) + BigInt::one();
    let term = |coefficient: i64, exponent: BigInt| {
        c.mul_(vec![c.int(coefficient), c.pow_(&x, &c.integer(exponent))])
    };
    let p = c.add_(vec![term(6, &n + 1), term(4, n.clone())]);
    let q = term(12, &n - 1);
    let actual = c.cancel_monomial_denominator(&p, &q).unwrap();
    let expected = c.div_(
        &c.add_(vec![term(3, 2.into()), term(2, 1.into())]),
        &c.int(6),
    );
    assert_eq!(actual, expected);
}

#[test]
fn unsupported_domains_and_nonmonomial_denominators() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let add = c.add_(vec![x.clone(), c.one()]);
    assert!(c.cancel_monomial_denominator(&c.one(), &add).is_none());
    assert!(c.cancel_monomial_denominator(&c.float(0.5), &x).is_none());
    assert!(c.cancel_monomial_denominator(&x, &c.zero()).is_none());
}
