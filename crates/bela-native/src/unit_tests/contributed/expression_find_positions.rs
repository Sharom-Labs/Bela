use super::op_expression_head::{call, call_with, context, expr, items, sample};
use crate::Value;

#[test]
fn test_expression_find_positions() {
    let c = context();
    let x = c.symbol("x");
    let e = sample();
    let positions = |keywords: Vec<(&str, Value)>| {
        call_with(
            "find_positions",
            vec![Value::Expr(e.clone()), Value::Expr(x.clone())],
            keywords,
        )
        .map(items)
    };
    let all = positions(vec![]).unwrap();
    assert_eq!(all.len(), 2);
    // Each position indexes back to its node.
    for item in &all {
        let Value::Tuple(pair) = item else {
            panic!("expected (node, path)")
        };
        assert_eq!(expr(pair[0].clone()), x);
        let at = call("at", vec![Value::Expr(e.clone()), pair[1].clone()]).unwrap();
        assert_eq!(expr(at), x);
    }
    let first = positions(vec![("per_unique_match", Value::int(1))]).unwrap();
    assert_eq!(first.len(), 1);
    assert!(positions(vec![("per_unique_match", Value::Bool(true))]).is_err());
    assert!(positions(vec![("per_unique_match", Value::int(-1))]).is_err());
}
