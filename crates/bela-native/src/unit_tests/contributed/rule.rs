use super::op_expression_head::{call, call_with, context, expr, sin};
use crate::Value;

#[test]
fn test_rule() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let u = expr(call("PatternVariable", vec![Value::str("u")]).unwrap());
    // sin(u) -> u, as a one-rule set: rules are values, and a rule set is
    // an ordered list of them.
    let rule = call("Rule", vec![Value::Expr(sin(&u)), Value::Expr(u.clone())]).unwrap();
    let e = c.add([sin(&x), y.clone()]).unwrap();
    let out = call(
        "replace_matching",
        vec![Value::Expr(e.clone()), Value::List(vec![rule.clone()])],
    )
    .unwrap();
    assert_eq!(expr(out), c.add([x.clone(), y.clone()]).unwrap());
    // A lone rule is not a rule set.
    assert!(call("replace_matching", vec![Value::Expr(e.clone()), rule]).is_err());
    // where=: the rule fires only where the condition is definitely true.
    let positive = c
        .relational(bela_core::Compound::StrictLessThan, &c.zero(), &u)
        .unwrap();
    let guarded = call_with(
        "Rule",
        vec![Value::Expr(sin(&u)), Value::Expr(u.clone())],
        vec![("where", Value::Expr(positive))],
    )
    .unwrap();
    let out = call("replace_matching", vec![Value::Expr(e.clone()), Value::List(vec![guarded])]).unwrap();
    assert_eq!(expr(out), e);
}
