use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_function_declaration() {
    bela_engine::install_all();
    let core = Context::new();
    let cx = Ctx::new(&core, &NativeHost);
    let run = |name, args, kwargs| {
        let op = find(name).unwrap();
        op.run(&cx, &bind(op, args, kwargs).unwrap()).unwrap()
    };
    let f = run(
        "native.Function",
        vec![Value::str("f")],
        vec![("antiperiod", Value::int(3))],
    );
    let Value::Dict(record) = run("function_declaration", vec![f], vec![]) else {
        panic!("expected declaration fields");
    };
    let period = record
        .iter()
        .find(|(name, _)| cx.string_value(name).as_deref() == Some("induced_period"));
    assert_eq!(
        period.and_then(|(_, e)| e.as_expr()),
        Some(&cx.core.integer(6))
    );
}
