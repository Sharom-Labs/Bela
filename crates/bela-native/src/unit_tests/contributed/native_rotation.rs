use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::{Context, Expr, matrix_data::Matrix, matrix_node};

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
fn r(op: &str, args: Vec<Value>) -> Value {
    run(&format!("NativeRotation.{op}"), args)
}
fn i(n: i64) -> Value {
    Value::int(n)
}
fn as_expr(v: &Value) -> &Expr {
    v.as_expr().unwrap()
}
fn v(xs: [i64; 3]) -> Value {
    run("native.Vector", xs.into_iter().map(i).collect())
}
fn x() -> Value {
    v([1, 0, 0])
}
fn y() -> Value {
    v([0, 1, 0])
}
fn z() -> Value {
    v([0, 0, 1])
}
fn pi_over(n: i64) -> Value {
    Value::Expr(core().div(&core().pi(), &core().int(n)).unwrap())
}
fn yaw() -> Value {
    r("axis_angle", vec![z(), pi_over(2)])
}
fn apply(a: Value, b: Value) -> Value {
    r("__call__", vec![a, b])
}
fn same(a: Value, b: Value) {
    assert_eq!(as_expr(&a), as_expr(&b));
}
fn matrix(xs: [i64; 9]) -> Value {
    let c = core();
    Value::Expr(matrix_node::from_matrix(
        c,
        &Matrix::new(3, 3, xs.map(|n| c.int(n)).into()),
    ))
}
fn quarter_turn() -> Value {
    matrix([0, -1, 0, 1, 0, 0, 0, 0, 1])
}
/// The same entries as a native matrix, the type rotations return.
fn native(m: Value) -> Value {
    run("native.Matrix", vec![m])
}
fn angles(value: Value) -> Vec<Value> {
    let Value::Tuple(xs) = value else {
        panic!("expected a tuple");
    };
    xs
}

#[test]
fn test_rotation_so() {
    let c = core();
    let domain = run("native.SO", vec![i(3)]);
    let sym = invoke(
        "native.Symbol",
        vec![Value::str("R")],
        &[("domain", domain.clone())],
    )
    .unwrap();
    assert!(c.set_in(as_expr(&domain), as_expr(&sym)).unwrap());
    let m = r("to_matrix", vec![sym]);
    let product = run(
        "NativeMatrix.__mul__",
        vec![run("NativeMatrix.T", vec![m.clone()]), m],
    );
    same(product, run("NativeMatrix.identity", vec![i(3)]));
}

#[test]
fn test_rotation_axis_angle() {
    same(
        apply(r("axis_angle", vec![v([0, 0, 5]), pi_over(2)]), x()),
        y(),
    );
}

#[test]
fn test_rotation_quaternion() {
    let q = invoke(
        "NativeRotation.quaternion",
        vec![],
        &[("w", i(2)), ("x", i(0)), ("y", i(0)), ("z", i(2))],
    )
    .unwrap();
    same(apply(q, x()), y());
    assert!(
        invoke(
            "NativeRotation.quaternion",
            vec![i(2), i(0), i(0), i(2)],
            &[]
        )
        .is_err()
    );
}

#[test]
fn test_rotation_euler() {
    let q = invoke(
        "NativeRotation.euler",
        vec![Value::str("zy"), Value::Tuple(vec![pi_over(2), pi_over(2)])],
        &[("axes", Value::str("fixed"))],
    )
    .unwrap();
    same(apply(q, z()), x());
}

#[test]
fn test_rotation_matrix() {
    let source = quarter_turn();
    let rotation = r("matrix", vec![source.clone()]);
    same(apply(rotation.clone(), y()), v([-1, 0, 0]));
    let from_native = r("matrix", vec![native(source.clone())]);
    same(apply(from_native, y()), v([-1, 0, 0]));
    let singular = matrix([0, 0, 0, 0, 1, 0, 0, 0, 1]);
    assert!(
        core()
            .subs(as_expr(&rotation), as_expr(&source), as_expr(&singular))
            .is_err()
    );
    assert!(
        invoke(
            "NativeRotation.matrix",
            vec![matrix([-1, 0, 0, 0, 1, 0, 0, 0, 1])],
            &[]
        )
        .is_err()
    );
}

#[test]
fn test_rotation_from_to() {
    same(
        apply(r("from_to", vec![v([0, 4, 0]), v([0, 0, -2])]), y()),
        v([0, 0, -1]),
    );
    assert!(invoke("NativeRotation.from_to", vec![x(), v([-1, 0, 0])], &[]).is_err());
}

#[test]
fn test_rotation_planar() {
    let make = |a, b| run("native.Point", vec![i(a), i(b)]);
    same(
        apply(r("planar", vec![pi_over(2)]), make(3, -4)),
        make(4, 3),
    );
}

#[test]
fn test_rotation_identity() {
    same(apply(r("identity", vec![i(3)]), x()), x());
    assert!(invoke("NativeRotation.identity", vec![i(0)], &[]).is_err());
}

#[test]
fn test_rotation_apply() {
    let p = |a, b| run("native.Point", vec![i(a), i(b), i(3)]);
    same(apply(yaw(), p(4, -2)), p(2, 4));
}

#[test]
fn test_rotation_compose() {
    let pitch = r("axis_angle", vec![y(), pi_over(2)]);
    same(apply(r("__mul__", vec![pitch, yaw()]), x()), y());
    // `R * v` applies, as calling does.
    same(r("__mul__", vec![yaw(), x()]), y());
    let err = invoke("NativeRotation.__mul__", vec![yaw(), i(2)], &[]).unwrap_err();
    assert!(err.to_string().contains("scalar"));
}

#[test]
fn test_rotation_inverse() {
    same(apply(r("inverse", vec![yaw()]), x()), v([0, -1, 0]));
}

#[test]
fn test_rotation_angle() {
    same(r("angle", vec![yaw()]), pi_over(2));
    same(
        r("angle", vec![r("identity", vec![i(3)])]),
        Value::Expr(core().zero()),
    );
}

#[test]
fn test_rotation_axis() {
    same(r("axis", vec![yaw()]), z());
    assert!(invoke("NativeRotation.axis", vec![r("identity", vec![i(3)])], &[]).is_err());
}

#[test]
fn test_rotation_to_matrix() {
    same(r("to_matrix", vec![yaw()]), native(quarter_turn()));
}

#[test]
fn test_rotation_to_quaternion() {
    let q = angles(r(
        "to_quaternion",
        vec![r("matrix", vec![matrix([-1, 0, 0, 0, 1, 0, 0, 0, -1])])],
    ));
    assert_eq!(
        q.iter().map(as_expr).cloned().collect::<Vec<_>>(),
        [core().zero(), core().zero(), core().one(), core().zero()]
    );
}

#[test]
fn test_rotation_to_axis_angle() {
    let pair = angles(r("to_axis_angle", vec![yaw()]));
    same(pair[0].clone(), z());
    same(pair[1].clone(), pi_over(2));
}

#[test]
fn test_rotation_to_euler() {
    let q = invoke(
        "NativeRotation.to_euler",
        vec![yaw(), Value::str("xyz")],
        &[("axes", Value::str("fixed"))],
    )
    .unwrap();
    let rebuilt = invoke(
        "NativeRotation.euler",
        vec![Value::str("xyz"), q],
        &[("axes", Value::str("fixed"))],
    )
    .unwrap();
    same(r("to_matrix", vec![rebuilt]), native(quarter_turn()));
}

#[test]
fn test_rotation_slerp() {
    let left = r("planar", vec![pi_over(-4)]);
    let right = r("planar", vec![pi_over(4)]);
    let t = Value::Expr(core().rational(1, 2).unwrap());
    let middle = r("slerp", vec![left, right, t]);
    let point = run("native.Point", vec![i(3), i(4)]);
    same(apply(middle, point.clone()), point);
}
