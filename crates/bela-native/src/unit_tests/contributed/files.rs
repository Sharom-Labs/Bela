// Files without a Python runtime: the conversions of the engine itself.
use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

fn run(name: &str, value: Value) -> Result<Value, crate::NativeError> {
    let ctx = Ctx::new(Context::global(), &NativeHost);
    let op = find(name).unwrap();
    op.run(&ctx, &bind::<&str>(op, vec![value], []).unwrap())
}

#[test]
fn test_to_bytes() {
    let c = Context::global();
    let half_x = Value::Expr(c.half() * c.symbol("x"));
    let first = run("to_bytes", half_x.clone()).unwrap();
    let second = run("to_bytes", half_x).unwrap();
    assert!(matches!((&first, &second), (Value::Bytes(a), Value::Bytes(b)) if a == b));
}

#[test]
fn test_from_bytes() {
    let c = Context::global();
    let e = c.half() * c.symbol("x");
    let list = Value::List(vec![Value::Expr(e.clone()), Value::int(3)]);
    let file = run("to_bytes", list).unwrap();
    let Value::List(again) = run("from_bytes", file).unwrap() else {
        panic!("expected a list")
    };
    assert!(
        matches!(&again[..], [Value::Expr(a), Value::Int(n)] if *a == e && n.to_i64() == Some(3))
    );
    assert!(run("from_bytes", Value::Bytes([0; 8].into())).is_err());
}
