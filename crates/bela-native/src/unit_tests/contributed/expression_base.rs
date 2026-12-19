use super::op_expression_head::{context, of};

#[test]
fn test_expression_base() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    assert_eq!(of("base", &c.pow(&x, &c.int(3)).unwrap()).unwrap(), x);
    let sum = c.add([x.clone(), y.clone()]).unwrap();
    let reciprocal = c.pow(&sum, &c.int(-1)).unwrap();
    assert_eq!(of("base", &reciprocal).unwrap(), sum);
    // Other heads have no base.
    assert!(of("base", &c.mul([x, y]).unwrap()).is_err());
}
