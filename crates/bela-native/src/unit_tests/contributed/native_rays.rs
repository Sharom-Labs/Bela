use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::Context;

fn invoke(name: &str, args: Vec<Value>, kw: &[(&str, Value)]) -> Result<Value> {
    bela_engine::install_all();
    let op = find(name).unwrap();
    op.run(
        &Ctx::new(Context::global(), &NativeHost),
        &bind(op, args, kw.iter().cloned())?,
    )
}

fn run(name: &str, args: Vec<Value>) -> Value {
    invoke(name, args, &[]).unwrap()
}
fn point(x: i64, y: i64) -> Value {
    run("native.Point", vec![Value::int(x), Value::int(y)])
}
fn vector(x: i64, y: i64) -> Value {
    run("native.Vector", vec![Value::int(x), Value::int(y)])
}
fn same(a: Value, b: Value) {
    assert_eq!(a.as_expr().unwrap(), b.as_expr().unwrap());
}

fn ray() -> Value {
    invoke(
        "native.Ray",
        vec![],
        &[("origin", point(1, 2)), ("toward", point(1, 5))],
    )
    .unwrap()
}

#[test]
fn test_ray_new() {
    same(
        ray(),
        invoke(
            "native.Ray",
            vec![],
            &[("origin", point(1, 2)), ("direction", vector(0, 3))],
        )
        .unwrap(),
    );
    assert!(
        invoke(
            "native.Ray",
            vec![],
            &[("origin", point(1, 2)), ("toward", point(1, 2))]
        )
        .is_err()
    );
}

#[test]
fn test_ray_origin() {
    same(run("NativeRay.origin", vec![ray()]), point(1, 2));
}

#[test]
fn test_ray_direction() {
    same(run("NativeRay.direction", vec![ray()]), vector(0, 3));
}

#[test]
fn test_ray_at_parameter() {
    same(
        run("NativeRay.at_parameter", vec![ray(), Value::int(1)]),
        point(1, 5),
    );
}

#[test]
fn test_ray_at_distance() {
    same(
        run("NativeRay.at_distance", vec![ray(), Value::int(1)]),
        point(1, 3),
    );
}

#[test]
fn test_ray_normalized() {
    let unit = run("NativeRay.normalized", vec![ray()]);
    same(
        run("NativeRay.at_parameter", vec![unit, Value::int(2)]),
        point(1, 4),
    );
}

#[test]
fn test_ray_direction_is_unit() {
    assert!(matches!(
        run("NativeRay.direction_is_unit", vec![ray()]),
        Value::Bool(false)
    ));
    let unit = run("NativeRay.normalized", vec![ray()]);
    assert!(matches!(
        run("NativeRay.direction_is_unit", vec![unit]),
        Value::Bool(true)
    ));
}
