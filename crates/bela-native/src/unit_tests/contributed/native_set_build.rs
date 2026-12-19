use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_native_set_build() {
    bela_engine::install_all();
    let c = Context::global();
    let cx = Ctx::new(c, &NativeHost);
    let make = find("native._set_build").unwrap();
    let range = make
        .run(
            &cx,
            &bind::<&str>(
                make,
                vec![
                    Value::str("Range"),
                    Value::int(1),
                    Value::int(5),
                    Value::int(2),
                ],
                [],
            )
            .unwrap(),
        )
        .unwrap();
    let apply = find("native._set_apply").unwrap();
    let check = |n| {
        let args = bind::<&str>(
            apply,
            vec![range.clone(), Value::str("in"), Value::int(n)],
            [],
        )
        .unwrap();
        apply.run(&cx, &args).unwrap()
    };
    assert!(matches!(check(3), Value::Bool(true)));
    assert!(matches!(check(5), Value::Bool(false)));
}
