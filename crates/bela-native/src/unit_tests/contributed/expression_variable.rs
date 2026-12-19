use super::op_expression_head::{context, of, sin};

#[test]
fn test_expression_variable() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let f = sin(&c.mul([x.clone(), y.clone()]).unwrap());
    let limit = c.limit_node(&f, &y, &c.int(0), "+").unwrap();
    assert_eq!(of("variable", &limit).unwrap(), y);
    let derivative = c.derivative(&f, &[(x, c.one())], false).unwrap();
    assert!(of("variable", &derivative).is_err());
}
