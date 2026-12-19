use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_digit_counts() {
    let op = find("digit_counts").unwrap();
    let args = bind(op, vec![Value::int(13)], [("base", Value::int(2))]).unwrap();
    let Value::Dict(counts) = op
        .run(&Ctx::new(Context::global(), &NativeHost), &args)
        .unwrap()
    else {
        panic!("expected a digit histogram")
    };
    assert!(counts.iter().any(|(d, n)| matches!((d, n), (Value::Int(d), Value::Int(n)) if d.to_i64() == Some(1) && n.to_i64() == Some(3))));
}
