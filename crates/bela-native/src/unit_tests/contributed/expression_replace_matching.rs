use super::op_expression_head::{call, context, expr, sin};
use crate::Value;

#[test]
fn test_expression_replace_matching() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let shared = |leaf: &bela_core::Expr| {
        let mut e = leaf.clone();
        for _ in 0..60 {
            e = c.add([e.clone(), sin(&e)]).unwrap();
        }
        e
    };
    let replace = |e, q, value| {
        expr(
            call(
                "replace_matching",
                vec![Value::Expr(e), q, Value::Expr(value)],
            )
            .unwrap(),
        )
    };
    // Memoized per distinct subexpression: 2**60 occurrences of x, but
    // only 61 distinct nodes to rebuild.
    assert_eq!(
        replace(shared(&x), Value::Expr(x.clone()), y.clone()),
        shared(&y)
    );
    // A head query replaces the nodes with that head.
    let sine = call("head", vec![Value::Expr(sin(&x))]).unwrap();
    assert_eq!(replace(sin(&sin(&x)), sine, y.clone()), y);
}
