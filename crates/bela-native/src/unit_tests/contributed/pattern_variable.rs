use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Context, Expr, Func};

fn variable(ctx: &Ctx<'_>, name: &str) -> Option<Value> {
    let op = find("native.PatternVariable").unwrap();
    let a = bind(op, vec![Value::str(name)], [] as [(&str, Value); 0]).ok()?;
    op.run(ctx, &a).ok()
}

#[test]
fn test_pattern_variable() {
    bela_engine::install_all();
    let c = Context::global();
    let ctx = Ctx::new(c, &NativeHost);
    let u: Expr = variable(&ctx, "u").unwrap().as_expr().unwrap().clone();
    let x = c.symbol("x");
    // sin(u) matches sin(x + 1) with u = x + 1; replacing by the template u
    // unwraps it.
    let inner = c.add([x.clone(), c.one()]).unwrap();
    let subject = c.func(Func::Sin, std::slice::from_ref(&inner)).unwrap();
    let pattern = c.func(Func::Sin, std::slice::from_ref(&u)).unwrap();
    let op = find("native.replace_matching").unwrap();
    let a = bind(
        op,
        vec![Value::Expr(subject), Value::Expr(pattern), Value::Expr(u.clone())],
        [] as [(&str, Value); 0],
    )
    .unwrap();
    assert_eq!(op.run(&ctx, &a).unwrap().as_expr(), Some(&inner));
    assert!(variable(&ctx, "1u").is_none());
}
