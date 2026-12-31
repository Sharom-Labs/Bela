use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_solve_many() {
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let parsed = |s: &str| bela_parsing::sympy::parse_expr(c, s).unwrap();
    let given = |s: &str| Value::Expr(parsed(s));
    let op = find("solve_many").unwrap();
    let arguments = vec![
        Value::List(vec![given("x**2 - 1"), given("x - y")]),
        given("x"),
    ];
    let out = op
        .run(&ctx, &bind::<&str>(op, arguments, []).unwrap())
        .unwrap();
    let Value::List(results) = out else {
        panic!("expected an ordered list")
    };
    let roots = |v: &Value| match v {
        Value::List(roots) => roots.len(),
        _ => panic!("expected the roots"),
    };
    assert_eq!(results.iter().map(roots).collect::<Vec<_>>(), [2, 1]);
}
