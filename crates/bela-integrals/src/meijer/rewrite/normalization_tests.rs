use super::*;

#[test]
fn normalize_positive_scalar_powers_created_by_splitting() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let i = c.imaginary_unit();
    let power = c.div_(&i, &c.int(2));
    let variable = c.pow_(&x, &c.int(2));
    let base = c.div_(&variable, &c.int(4));
    let input = c.pow_(&base, &power);
    let expected = c.mul_(vec![c.pow_(&c.int(2), &c.neg_(&i)), c.pow_(&x, &i)]);
    assert_eq!(normalize(&c, &input).unwrap(), expected);
}
