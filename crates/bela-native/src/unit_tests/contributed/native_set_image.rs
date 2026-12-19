use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Compound, Context};

#[test]
fn test_native_set_image() {
    bela_engine::install_all();
    let c = Context::global();
    let cx = Ctx::new(c, &NativeHost);
    let run = |name, args| {
        let op = find(name).unwrap();
        op.run(&cx, &bind::<&str>(op, args, []).unwrap()).unwrap()
    };
    let z = c.set_singleton(Compound::Integers);
    let n = c.symbol("n");
    let lam = c
        .lambda1(&n, &c.mul([c.integer(2), n.clone()]).unwrap())
        .unwrap();
    let image = run("native._set_image", vec![Value::Expr(z), Value::Expr(lam)]);
    for (point, expected) in [(2, true), (3, false)] {
        let member = run(
            "native._set_apply",
            vec![image.clone(), Value::str("in"), Value::int(point)],
        );
        assert!(matches!(member, Value::Bool(b) if b == expected));
    }
}
