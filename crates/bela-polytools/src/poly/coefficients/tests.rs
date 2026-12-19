use super::*;

#[test]
fn collecting_multiple_generators_keeps_the_symbolic_coefficient() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let a = c.symbol("a");
    let xy2 = c.mul_(vec![x.clone(), c.pow_(&y, &c.int(2))]);
    let expression = c.add_(vec![c.mul_(vec![a.clone(), xy2.clone()]), y.clone()]);
    let entries = coefficients(&c, &expression, &[y.clone(), x]).unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries.contains(&(xy2, a)));
    assert!(entries.contains(&(y, c.one())));
}
