use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Context, Func};

#[test]
fn test_native_simplify_progressively() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let n = c.integer(2);
    let square = |f| {
        c.pow(&c.func(f, std::slice::from_ref(&n)).unwrap(), &n)
            .unwrap()
    };
    let e = c.add([square(Func::Sin), square(Func::Cos)]).unwrap();
    let op = find("native.simplify.progressively").unwrap();
    let start = |limit| {
        let a = bind(
            op,
            vec![Value::Expr(e.clone()), Value::str("trig")],
            [("budget", Value::int_u64(limit))],
        )
        .unwrap();
        let Value::Iter(iter) = op.run(&ctx, &a).unwrap() else {
            panic!("expected a simplification stream")
        };
        iter
    };
    assert!(start(0).lock().unwrap()().unwrap().is_none());
    let stream = start(1);
    let mut next = stream.lock().unwrap();
    assert_eq!(next().unwrap().unwrap().as_expr(), Some(&c.one()));
    assert!(next().unwrap().is_none());
}
