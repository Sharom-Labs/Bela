use super::op_expression_head::{call, context, expr, items, sin};
use crate::Value;

#[test]
fn test_expression_find() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let e = c
        .add([c.pow(&sin(&x), &c.int(2)).unwrap(), sin(&x), sin(&y)])
        .unwrap();
    let find = |q: Value| {
        let mut found: Vec<(String, i64)> =
            items(call("find", vec![Value::Expr(e.clone()), q]).unwrap())
                .into_iter()
                .map(|item| {
                    let Value::Tuple(pair) = item else {
                        panic!("expected (node, count)")
                    };
                    let Value::Int(n) = &pair[1] else {
                        panic!("expected a count")
                    };
                    (
                        expr(pair[0].clone()).to_string(),
                        n.to_big().try_into().unwrap(),
                    )
                })
                .collect();
        found.sort();
        found
    };
    // A head query: each distinct sine once, with its occurrence count.
    let sine = call("head", vec![Value::Expr(sin(&y))]).unwrap();
    assert_eq!(
        find(sine),
        [(sin(&x).to_string(), 2), (sin(&y).to_string(), 1)]
    );
    assert_eq!(find(Value::Expr(x.clone())), [(x.to_string(), 2)]);
    assert!(find(Value::Expr(c.symbol("z"))).is_empty());
}
