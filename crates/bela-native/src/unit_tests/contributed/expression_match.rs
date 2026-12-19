use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Context, Func};

#[test]
fn test_expression_match() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let make = find("native.PatternVariable").unwrap();
    let var = |name| {
        let a = bind(make, vec![Value::str(name)], [] as [(&str, Value); 0]).unwrap();
        make.run(&ctx, &a).unwrap().as_expr().unwrap().clone()
    };
    let (u, v) = (var("u"), var("v"));
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let sin_y = c.func(Func::Sin, std::slice::from_ref(&y)).unwrap();
    let subject = c.add([x.clone(), sin_y, z.clone()]).unwrap();
    let pattern = c
        .add([
            u.clone(),
            c.func(Func::Sin, std::slice::from_ref(&v)).unwrap(),
        ])
        .unwrap();
    let op = find("native.match").unwrap();
    let run = |e, p| {
        let a = bind(
            op,
            vec![Value::Expr(e), Value::Expr(p)],
            [] as [(&str, Value); 0],
        )
        .unwrap();
        op.run(&ctx, &a).unwrap()
    };
    // u absorbs the other terms of the sum.
    let found = run(subject.clone(), pattern);
    // A Match: true, with the matched node and the bindings by variable.
    assert!(crate::payload::truth(&ctx, &found).unwrap().unwrap());
    let node = crate::payload::get_attr(&ctx, &found, "node").unwrap().unwrap();
    assert!(matches!(node, crate::payload::Attempt::Handled(Value::Expr(n)) if n == subject));
    let get = |k: &bela_core::Expr| {
        crate::payload::item(&ctx, &found, &Value::Expr(k.clone()))
            .and_then(Result::ok)
            .and_then(|x| x.as_expr().cloned())
    };
    assert_eq!(get(&u), Some(c.add([x.clone(), z]).unwrap()));
    assert_eq!(get(&v), Some(y));
    // Never algebraic: 2*u does not match 4.
    let twice = c.mul([c.integer(2), u]).unwrap();
    assert!(matches!(run(c.integer(4), twice), Value::None));
}
