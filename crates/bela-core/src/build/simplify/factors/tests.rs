use super::*;

#[test]
fn numeric_comparison_error_and_recovery() {
    let c = Context::new();
    assert!(matches!(
        c.factors_of(&c.special(Special::NaN)),
        Err(Error::Type(message)) if message == "Invalid NaN comparison"
    ));
    assert!(c.factors_of(&c.one()).unwrap().is_one());
    assert!(c.factors_of(&c.zero()).unwrap().is_zero());
}

#[test]
fn mul_div() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let a = c
        .factors_of(&c.mul_(vec![c.pow_(&x, &c.int(5)), c.pow_(&y, &c.int(3))]))
        .unwrap();
    let b = c.factors_of(&c.pow_(&y, &c.int(4))).unwrap();
    let (q, r) = c.factors_div(&a, &b).unwrap();
    assert_eq!(c.factors_as_expr(&q), c.pow_(&x, &c.int(5)));
    assert_eq!(c.factors_as_expr(&r), y);
}
