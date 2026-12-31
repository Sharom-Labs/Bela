use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_summation_many() {
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let parsed = |s: &str| bela_parsing::sympy::parse_expr(c, s).unwrap();
    let given = |s: &str| Value::Expr(parsed(s));
    let op = find("summation_many").unwrap();
    let arguments = vec![
        Value::List(vec![given("x"), given("y")]),
        given("(x, 1, 3)"),
    ];
    let out = op
        .run(&ctx, &bind::<&str>(op, arguments, []).unwrap())
        .unwrap();
    let Value::List(results) = out else {
        panic!("expected an ordered list")
    };
    let expected = ["6", "3*y"];
    assert_eq!(results.len(), expected.len());
    for (result, expected) in results.iter().zip(expected) {
        assert!(matches!(result, Value::Expr(e) if *e == parsed(expected)));
    }
}
