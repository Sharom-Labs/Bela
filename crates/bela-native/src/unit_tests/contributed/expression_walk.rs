use super::op_expression_head::{call_with, context, expr, items, sin};
use crate::Value;

#[test]
fn test_expression_walk() {
    let c = context();
    let x = c.symbol("x");
    let s = sin(&x);
    let e = c.pow(&s, &x).unwrap();
    let walk = |keywords: Vec<(&str, Value)>| {
        call_with("walk", vec![Value::Expr(e.clone())], keywords).map(items)
    };
    let nodes = |values: Vec<Value>| values.into_iter().map(expr).collect::<Vec<_>>();
    let post = || ("order", Value::str("postorder"));
    assert_eq!(
        nodes(walk(vec![]).unwrap()),
        [e.clone(), s.clone(), x.clone(), x.clone()]
    );
    assert_eq!(
        nodes(walk(vec![post()]).unwrap()),
        [x.clone(), s.clone(), x.clone(), e.clone()]
    );
    let unique = nodes(walk(vec![post(), ("unique", Value::Bool(true))]).unwrap());
    assert_eq!(unique, [x, s, e.clone()]);
    let paths: Vec<Vec<i64>> = walk(vec![("positions", Value::Bool(true))])
        .unwrap()
        .into_iter()
        .map(|item| {
            let Value::Tuple(pair) = item else {
                panic!("expected (node, path)")
            };
            items(pair[1].clone())
                .into_iter()
                .map(|i| match i {
                    Value::Int(n) => n.to_big().try_into().unwrap(),
                    _ => panic!("expected an index"),
                })
                .collect()
        })
        .collect();
    assert_eq!(paths, [vec![], vec![0], vec![0, 0], vec![1]]);
    assert!(walk(vec![("order", Value::str("inorder"))]).is_err());
}
