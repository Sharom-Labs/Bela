use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_interval() {
    bela_engine::install_all();
    let c = Context::global();
    let cx = Ctx::new(c, &NativeHost);
    let make = find("native.Interval").unwrap();
    let s = make
        .run(
            &cx,
            &bind(
                make,
                vec![Value::int(0), Value::int(1)],
                [("left_open", Value::Bool(true))],
            )
            .unwrap(),
        )
        .unwrap();
    let apply = find("native._set_apply").unwrap();
    let args = bind::<&str>(apply, vec![s, Value::str("minimum")], []).unwrap();
    assert!(
        apply
            .run(&cx, &args)
            .unwrap_err()
            .to_string()
            .contains("its infimum is 0")
    );
}
