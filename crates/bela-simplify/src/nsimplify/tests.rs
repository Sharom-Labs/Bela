use super::*;

#[test]
fn limit_denominator_matches_fractions() {
    crate::test_support::install_subsystems();
    // Fraction(3141592653589793, 10**15).limit_denominator(1000) == 355/113
    let (p, q) = limit_denominator(
        &BigInt::from(3_141_592_653_589_793i64),
        &BigInt::from(1_000_000_000_000_000i64),
        &BigInt::from(1000),
    );
    assert_eq!((p, q), (BigInt::from(355), BigInt::from(113)));
}

#[test]
fn decimal_strings() {
    crate::test_support::install_subsystems();
    assert_eq!(
        rational_from_decimal("1.25"),
        Some((BigInt::from(125), BigInt::from(100)))
    );
    assert_eq!(
        rational_from_decimal("-3e2"),
        Some((BigInt::from(-300), BigInt::one()))
    );
}

#[test]
fn parses_identify_formulas() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let e = c.parse_identified("((1+sqrt(5))/2)").unwrap();
    let half = c.rational(1, 2).unwrap();
    let sqrt5 = c.pow_(&c.int(5), &half);
    assert_eq!(e, c.add_(vec![half.clone(), c.mul_(vec![half, sqrt5])]));
    let e = c.parse_identified("-(2**(1/3)*pi)").unwrap();
    let cube_root = c.pow_(&c.int(2), &c.rational(1, 3).unwrap());
    assert_eq!(e, c.mul_(vec![c.int(-1), cube_root, c.pi()]));
}
