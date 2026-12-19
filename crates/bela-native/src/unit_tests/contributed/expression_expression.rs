use super::op_expression_head::{context, of, sin};

#[test]
fn test_expression_expression() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let f = sin(&c.mul([x.clone(), y]).unwrap());
    let derivative = c.derivative(&f, &[(x.clone(), c.one())], false).unwrap();
    assert_eq!(of("expression", &derivative).unwrap(), f);
    let ratio = c.mul([sin(&x), c.pow(&x, &c.int(-1)).unwrap()]).unwrap();
    let limit = c.limit_node(&ratio, &x, &c.int(0), "+").unwrap();
    assert_eq!(of("expression", &limit).unwrap(), ratio);
    assert!(of("expression", &f).is_err());
}
