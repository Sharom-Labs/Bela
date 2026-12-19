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
fn values(coords: [i64; 3]) -> Vec<Value> {
    coords.into_iter().map(Value::int).collect()
}
fn point(coords: [i64; 3]) -> Value {
    run("native.Point", values(coords))
}
fn vector(coords: [i64; 3]) -> Value {
    run("native.Vector", values(coords))
}
fn plane(normal: [i64; 3]) -> Value {
    invoke(
        "native.Plane",
        vec![],
        &[("point", point([0, 0, 1])), ("normal", vector(normal))],
    )
    .unwrap()
}
fn distance(plane: Value, q: [i64; 3], expected: i64) {
    let result = run("NativePlane.signed_distance", vec![plane, point(q)]);
    assert_eq!(result.as_expr().unwrap(), &Context::global().int(expected));
}

#[test]
fn test_plane_new() {
    distance(plane([0, 0, 2]), [2, 3, 1], 0);
    assert!(
        invoke(
            "native.Plane",
            vec![],
            &[("point", point([0, 0, 0])), ("normal", vector([0, 0, 0]))]
        )
        .is_err()
    );
}

#[test]
fn test_plane_through() {
    let a = point([1, 1, 2]);
    let b = point([1, 2, 2]);
    let c = point([2, 1, 2]);
    distance(run("NativePlane.through", vec![a, b, c]), [1, 1, 5], -3);
}

#[test]
fn test_plane_normal() {
    let normal = run("NativePlane.normal", vec![plane([0, 0, 2])]);
    let dot = run("EuclideanVector.dot", vec![normal, vector([1, 2, 3])]);
    assert_eq!(dot.as_expr().unwrap(), &Context::global().int(6));
}

#[test]
fn test_plane_signed_distance() {
    distance(plane([0, 0, 7]), [2, -3, -4], -5);
}
