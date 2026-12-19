use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Context, Func};

#[test]
fn test_expression_find_matches() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let make = find("native.PatternVariable").unwrap();
    let a = bind(make, vec![Value::str("u")], [] as [(&str, Value); 0]).unwrap();
    let u = make.run(&ctx, &a).unwrap().as_expr().unwrap().clone();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let sin = |e: &bela_core::Expr| c.func(Func::Sin, std::slice::from_ref(e)).unwrap();
    let subject = c.add([sin(&x), sin(&y)]).unwrap();
    let op = find("native.find_matches").unwrap();
    let a = bind(
        op,
        vec![Value::Expr(subject), Value::Expr(sin(&u))],
        [] as [(&str, Value); 0],
    )
    .unwrap();
    let Value::Iter(iter) = op.run(&ctx, &a).unwrap() else {
        panic!("expected a stream of matches")
    };
    let mut next = iter.lock().unwrap();
    let mut nodes = Vec::new();
    while let Some(item) = next().unwrap() {
        let node = crate::payload::get_attr(&ctx, &item, "node").unwrap().unwrap();
        let crate::payload::Attempt::Handled(Value::Expr(node)) = node else {
            panic!("expected a Match with its node")
        };
        nodes.push(node);
    }
    nodes.sort_by_key(|e| e.to_string());
    assert_eq!(nodes, [sin(&x), sin(&y)]);
}
