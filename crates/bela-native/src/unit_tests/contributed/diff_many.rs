use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_diff_many() {
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let parsed = |s: &str| bela_parsing::sympy::parse_expr(c, s).unwrap();
    let given = |s: &str| Value::Expr(parsed(s));
    let op = find("diff_many").unwrap();
    let arguments = vec![
        Value::List(vec![given("x**2*y"), given("sin(x)")]),
        given("x"),
    ];
    let out = op
        .run(&ctx, &bind::<&str>(op, arguments, []).unwrap())
        .unwrap();
    let Value::List(results) = out else {
        panic!("expected an ordered list")
    };
    let expected = ["2*x*y", "cos(x)"];
    assert_eq!(results.len(), expected.len());
    for (result, expected) in results.iter().zip(expected) {
        assert!(matches!(result, Value::Expr(e) if *e == parsed(expected)));
    }
}
