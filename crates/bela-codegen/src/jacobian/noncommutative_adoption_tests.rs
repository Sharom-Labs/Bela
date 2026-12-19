use super::*;
use crate::Context;
use crate::assume::Fact;
use crate::diff::diff;

#[test]
fn dag_and_reverse_entry_points_preserve_noncommuting_power_derivatives() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let a = c.symbol_with("A", &[(Fact::Commutative, false)]).unwrap();
    let b = c.symbol_with("B", &[(Fact::Commutative, false)]).unwrap();
    let base = c.add_(vec![c.mul_(vec![x.clone(), a]), b]);
    let expr = c.pow(&base, &c.int(2)).unwrap();
    let expected = c.derivative(&expr, &[(x.clone(), c.one())], false).unwrap();
    assert_eq!(diff(&expr, &x).unwrap(), expected);
    for mode in [
        JacobianMode::Forward,
        JacobianMode::Reverse,
        JacobianMode::Auto,
    ] {
        assert_eq!(
            jacobian(std::slice::from_ref(&expr), std::slice::from_ref(&x), mode).unwrap(),
            vec![vec![expected.clone()]]
        );
    }
}
