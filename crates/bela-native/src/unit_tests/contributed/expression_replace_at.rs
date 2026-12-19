use super::op_expression_head::{call, context, expr, items, path, sin};
use crate::Value;

#[test]
fn test_expression_replace_at() {
    let c = context();
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let replace = |e: &bela_core::Expr, paths: Vec<Value>, value: &bela_core::Expr| {
        call(
            "replace_at",
            vec![
                Value::Expr(e.clone()),
                Value::List(paths),
                Value::Expr(value.clone()),
            ],
        )
    };
    // Simultaneous replacement at several paths.
    let e = c.pow(&sin(&x), &x).unwrap();
    let both = replace(&e, vec![path(&[0, 0]), path(&[1])], &y).unwrap();
    assert_eq!(expr(both), c.pow(&sin(&y), &y).unwrap());
    // Rebuilt nodes go through construction rules again: x + y -> 2*y.
    let sum = c.add([x.clone(), y.clone()]).unwrap();
    let found = call(
        "find_positions",
        vec![Value::Expr(sum.clone()), Value::Expr(x.clone())],
    );
    let Value::Tuple(pair) = items(found.unwrap()).remove(0) else {
        panic!("expected (node, path)")
    };
    let twice = c.mul([c.int(2), y.clone()]).unwrap();
    assert_eq!(
        expr(replace(&sum, vec![pair[1].clone()], &y).unwrap()),
        twice
    );
    // Paths must not overlap and must lie inside the expression.
    assert!(replace(&e, vec![path(&[0]), path(&[0, 0])], &z).is_err());
    assert!(replace(&e, vec![path(&[2])], &z).is_err());
}
