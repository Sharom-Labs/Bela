use super::op_expression_head::{call, context, expr, items, sin};
use crate::Value;

#[test]
fn test_expression_variables() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let f = sin(&c.mul([x.clone(), y.clone()]).unwrap());
    let orders = [(x.clone(), c.int(2)), (y.clone(), c.one())];
    let derivative = c.derivative(&f, &orders, false).unwrap();
    let pairs: Vec<(_, _)> = items(call("variables", vec![Value::Expr(derivative)]).unwrap())
        .into_iter()
        .map(|pair| {
            let [v, n] = <[Value; 2]>::try_from(items(pair)).ok().unwrap();
            (expr(v), expr(n))
        })
        .collect();
    assert_eq!(pairs, orders);
    let limit = c.limit_node(&f, &x, &c.int(0), "+").unwrap();
    assert!(call("variables", vec![Value::Expr(limit)]).is_err());
}
