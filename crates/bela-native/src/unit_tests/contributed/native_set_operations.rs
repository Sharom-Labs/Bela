use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_set_operations() {
    bela_engine::install_all();
    let c = Context::global();
    let cx = Ctx::new(c, &NativeHost);
    let run = |name, args| {
        let op = find(name).unwrap();
        op.run(&cx, &bind::<&str>(op, args, []).unwrap()).unwrap()
    };
    let a = run(
        "native._set_build",
        vec![Value::str("FiniteSet"), Value::int(1), Value::int(2)],
    );
    let b = run(
        "native._set_build",
        vec![Value::str("FiniteSet"), Value::int(3)],
    );
    let union = run("native._set_apply", vec![a, Value::str("union"), b]);
    let three = run(
        "native._set_apply",
        vec![union.clone(), Value::str("contains"), Value::int(3)],
    );
    let four = run(
        "native._set_apply",
        vec![union, Value::str("contains"), Value::int(4)],
    );
    assert_eq!(three.as_expr(), Some(&c.boolean(true)));
    assert_eq!(four.as_expr(), Some(&c.boolean(false)));
}
