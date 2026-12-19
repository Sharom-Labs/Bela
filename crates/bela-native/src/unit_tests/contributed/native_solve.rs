#[test]
fn test_native_solve() {
    use crate::{Ctx, NativeHost, Value, bind, find};
    use bela_core::Context;

    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let (a, b, x) = (c.symbol("a"), c.symbol("b"), c.symbol("x"));
    let equation = c
        .add([c.mul([a.clone(), x.clone()]).unwrap(), b.clone(), c.int(-5)])
        .unwrap();
    let op = find("native.solve").unwrap();
    let args = bind(
        op,
        vec![
            Value::Expr(equation),
            Value::Tuple(vec![Value::Expr(a.clone()), Value::Expr(b.clone())]),
        ],
        std::iter::empty::<(&str, Value)>(),
    )
    .unwrap();
    let Value::Dict(result) = op.run(&ctx, &args).unwrap() else {
        panic!("expected a solution record")
    };
    let field = |name| {
        &result
            .iter()
            .find(|(k, _)| k.as_str() == Some(name))
            .unwrap()
            .1
    };
    let Value::Tuple(free) = field("free_unknowns") else {
        panic!("expected free unknowns")
    };
    assert_eq!(free[0].as_expr(), Some(&a));
    let Value::Dict(solved) = field("general_solution") else {
        panic!("expected solved unknowns")
    };
    assert_eq!(solved[0].0.as_expr(), Some(&b));
    let expr = solved[0].1.as_expr().unwrap();
    assert_eq!(
        c.replace_free(expr, &[(a, c.int(3)), (x, c.int(2))])
            .unwrap(),
        c.int(-1)
    );
}
