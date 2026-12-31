use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_simplify_many() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let parsed = |s: &str| bela_parsing::sympy::parse_expr(c, s).unwrap();
    let given = |s: &str| Value::Expr(parsed(s));
    let op = find("simplify_many").unwrap();
    let arguments = vec![Value::List(vec![
        given("sin(x)**2 + cos(x)**2"),
        given("(x**2 - 1)/(x - 1)"),
    ])];
    let out = op
        .run(&ctx, &bind::<&str>(op, arguments, []).unwrap())
        .unwrap();
    let Value::List(results) = out else {
        panic!("expected an ordered list")
    };
    let expected = ["1", "x + 1"];
    assert_eq!(results.len(), expected.len());
    for (result, expected) in results.iter().zip(expected) {
        assert!(matches!(result, Value::Expr(e) if *e == parsed(expected)));
    }
}
