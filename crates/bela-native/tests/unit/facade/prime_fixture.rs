use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::Context;

pub(super) fn call(name: &str, args: Vec<Value>) -> Result<Value> {
    let op = find(name).expect("public prime operation");
    op.run(
        &Ctx::new(Context::global(), &NativeHost),
        &bind::<&str>(op, args, [])?,
    )
}

pub(super) fn range(a: i64, b: i64) -> Value {
    call("primes", vec![Value::int(a), Value::int(b)]).unwrap()
}

pub(super) fn pull(iter: &Value) -> Option<i64> {
    let Value::Iter(next) = iter else {
        panic!("expected a prime iterator")
    };
    next.lock().unwrap()().unwrap().map(integer)
}

pub(super) fn integer(value: Value) -> i64 {
    let Value::Int(n) = value else {
        panic!("expected an integer")
    };
    n.to_big().try_into().unwrap()
}
