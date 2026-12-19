use super::*;

#[test]
fn exposed_infinite_coefficients_have_no_finite_complex_roots() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let sticky = c.mul_(vec![c.zoo(), y]);
    for f in [
        c.add_(vec![x.clone(), sticky.clone()]),
        c.add_(vec![c.div_(&c.one(), &x), sticky]),
        c.mul_(vec![c.zoo(), x.clone()]),
        c.add_(vec![
            c.func(Func::Tanh, std::slice::from_ref(&x)).unwrap(),
            c.zoo(),
        ]),
    ] {
        assert!(has_nonfinite_addend(&f));
        assert_eq!(c.solveset_complex(&f, &x).unwrap(), c.empty_set());
    }
}

#[test]
fn powers_and_functions_are_not_exposed_infinite_addends() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let sticky = c.mul_(vec![c.zoo(), y]);
    let inverse = c.pow_(&sticky, &c.int(-1));
    assert!(!has_nonfinite_addend(&inverse));
    let power = c.pow_(&c.special(Special::Infinity), &x);
    assert!(!has_nonfinite_addend(&power));
    let zero = c.pow_(&c.special(Special::Infinity), &c.int(-1));
    assert_eq!(zero, c.zero());
    assert_eq!(c.solveset_complex(&zero, &x).unwrap(), c.complexes());
    assert_eq!(
        c.solveset_complex(&c.sub_(&x, &c.one()), &x).unwrap(),
        c.finite_set(vec![c.one()], true).unwrap()
    );
}
