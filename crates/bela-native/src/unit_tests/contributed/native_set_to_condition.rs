use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Compound, Context};

#[test]
fn test_native_set_to_condition() {
    bela_engine::install_all();
    let c = Context::global();
    let cx = Ctx::new(c, &NativeHost);
    let run = |name, args| {
        let op = find(name).unwrap();
        op.run(&cx, &bind::<&str>(op, args, []).unwrap()).unwrap()
    };
    let evens = run(
        "native._set_apply",
        vec![
            Value::Expr(c.set_singleton(Compound::Integers)),
            Value::str("multiply"),
            Value::int(2),
        ],
    );
    let x = c.symbol("x");
    let condition = run(
        "native._set_to_condition",
        vec![evens, Value::Expr(x.clone())],
    );
    let condition = condition.as_expr().unwrap();
    assert_eq!(
        c.subs(condition, &x, &c.integer(4)).unwrap(),
        c.boolean(true)
    );
    assert_eq!(
        c.subs(condition, &x, &c.integer(3)).unwrap(),
        c.boolean(false)
    );
}
