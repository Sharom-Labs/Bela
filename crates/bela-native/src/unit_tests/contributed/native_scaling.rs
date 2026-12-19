use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::Context;

fn core() -> &'static Context {
    bela_engine::install_all();
    Context::global()
}

fn invoke(op: &str, args: Vec<Value>, kw: &[(&str, Value)]) -> Result<Value> {
    let op = find(op).unwrap();
    op.run(
        &Ctx::new(core(), &NativeHost),
        &bind(op, args, kw.iter().cloned())?,
    )
}

fn run(op: &str, args: Vec<Value>) -> Value {
    invoke(op, args, &[]).unwrap()
}
fn vector(xs: [i64; 3]) -> Value {
    run("native.Vector", xs.into_iter().map(Value::int).collect())
}
fn point(xs: [i64; 3]) -> Value {
    run("native.Point", xs.into_iter().map(Value::int).collect())
}
fn apply(t: Value, x: Value) -> Value {
    run("NativeAffineTransform.__call__", vec![t, x])
}
fn same(a: Value, b: Value) {
    assert_eq!(a.as_expr().unwrap(), b.as_expr().unwrap());
}

#[test]
fn test_scaling_constructor() {
    let pivot = point([2, 1, 0]);
    let factor = Value::Tuple([2, -3, 1].into_iter().map(Value::int).collect());
    let scale = invoke("native.Scaling", vec![factor], &[("about", pivot.clone())]).unwrap();
    same(apply(scale.clone(), pivot.clone()), pivot);
    same(apply(scale, point([3, 2, 1])), point([4, -2, 1]));
    assert!(invoke("native.Scaling", vec![Value::int(0)], &[]).is_err());
}

#[test]
fn test_scaling_along() {
    let d = vector([1, 1, 0]);
    let scale = run("NativeScaling.along", vec![d.clone(), Value::int(-2)]);
    same(apply(scale.clone(), d), vector([-2, -2, 0]));
    let transverse = vector([1, -1, 1]);
    same(apply(scale, transverse.clone()), transverse);
    assert!(
        invoke(
            "NativeScaling.along",
            vec![vector([0, 0, 0]), Value::int(2)],
            &[]
        )
        .is_err()
    );
}
