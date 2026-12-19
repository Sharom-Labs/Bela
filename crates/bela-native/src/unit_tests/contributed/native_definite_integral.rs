use crate::{Ctx, NativeHost, Value, bind::run_op, find};
use bela_core::Context;

#[test]
fn test_native_definite_integral() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let x = c.symbol("x");
    let square = c.pow(&x, &c.int(2)).unwrap();
    let op = find("native.integral").unwrap();
    let run = |arguments: Vec<Value>, over: (i64, i64)| {
        let over = Value::Tuple(vec![Value::int(over.0), Value::int(over.1)].into());
        run_op(&ctx, op, arguments, vec![("over", over)])
    };
    let variables = || vec![Value::Expr(square.clone()), Value::Expr(x.clone())];
    assert_eq!(run(variables(), (0, 3)).unwrap().as_expr(), Some(&c.int(9)));
    assert_eq!(
        run(variables(), (3, 0)).unwrap().as_expr(),
        Some(&c.int(-9))
    );
    let mut positional = variables();
    positional.push(Value::int(0));
    let error = run(positional, (0, 3)).unwrap_err();
    assert!(error.to_string().contains("over=(a, b)"));
}
