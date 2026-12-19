use super::*;
use crate::Context;

fn ctx() -> (Context, Expr, Expr) {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    (c, x, y)
}

#[test]
fn modes_keep_empty_shapes_repeated_inputs_and_validation() {
    crate::test_support::install_subsystems();
    let (c, x, y) = ctx();
    let product = &x * &y;
    let outputs = [product.clone(), product];
    let inputs = [x.clone(), x.clone(), y.clone()];
    let row = vec![y.clone(), y.clone(), x.clone()];
    for mode in [
        JacobianMode::Auto,
        JacobianMode::Forward,
        JacobianMode::Reverse,
    ] {
        assert_eq!(
            jacobian(&outputs, &inputs, mode).unwrap(),
            vec![row.clone(), row.clone()]
        );
        assert!(jacobian(&[], &inputs, mode).unwrap().is_empty());
        assert_eq!(jacobian(&outputs, &[], mode).unwrap(), vec![vec![], vec![]]);
        assert!(jacobian(&[], &[c.int(1)], mode).is_err());
    }
}
