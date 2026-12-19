use super::op_expression_head::{context, of};

#[test]
fn test_expression_point() {
    let c = context();
    let x = c.symbol("x");
    let reciprocal = c.pow(&x, &c.int(-1)).unwrap();
    for point in [c.int(0), c.oo()] {
        let limit = c.limit_node(&reciprocal, &x, &point, "+").unwrap();
        assert_eq!(of("point", &limit).unwrap(), point);
    }
    assert!(of("point", &reciprocal).is_err());
}
