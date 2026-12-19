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
fn frame(name: &str, kw: &[(&str, Value)]) -> Value {
    invoke("native.Frame", vec![Value::str(name)], kw).unwrap()
}
fn world() -> Value {
    run("native.world", vec![])
}
fn f(op: &str, a: Vec<Value>) -> Value {
    run(&format!("NativeFrame.{op}"), a)
}
fn xyz(op: &str, xs: [i64; 3]) -> Value {
    run(op, xs.into_iter().map(Value::int).collect())
}
fn p(xs: [i64; 3]) -> Value {
    xyz("native.Point", xs)
}
fn v(xs: [i64; 3]) -> Value {
    xyz("native.Vector", xs)
}
fn same(a: Value, b: Value) {
    assert_eq!(a.as_expr().unwrap(), b.as_expr().unwrap());
}
fn apply(pose: Value, x: Value) -> Value {
    run("NativeAffineTransform.__call__", vec![pose, x])
}
fn camera() -> Value {
    let halfpi = Value::Expr(core().div(&core().pi(), &core().int(2)).unwrap());
    let r = run("NativeRotation.axis_angle", vec![v([0, 0, 1]), halfpi]);
    let pose = invoke(
        "native.RigidTransform",
        vec![],
        &[("rotation", r), ("translation", v([2, 3, 4]))],
    )
    .unwrap();
    frame("cam", &[("pose", pose)])
}
fn tuple(value: Value) -> Vec<Value> {
    let Value::Tuple(xs) = value else {
        panic!("expected a tuple");
    };
    xs
}
fn projected(op: &str, args: Vec<Value>, expected: [i64; 3]) {
    let coords = tuple(run(op, args));
    assert_eq!(coords.len(), 3);
    for (value, x) in coords.into_iter().zip(expected) {
        same(value, Value::Expr(core().int(x)));
    }
}

#[test]
fn test_frame_world() {
    let w = world();
    assert!(f("parent", vec![w.clone()]).is_none());
    projected(
        "AffinePoint.coordinates",
        vec![f("origin", vec![w])],
        [0, 0, 0],
    );
}

#[test]
fn test_frame_constructor() {
    same(f("parent", vec![frame("base", &[])]), world());
    let err = invoke("native.Frame", vec![Value::str("ROOT")], &[]).unwrap_err();
    assert!(err.to_string().contains("from sympy_bela import world"));
}

#[test]
fn test_frame_tree() {
    let base = frame("base", &[]);
    let child = frame("cam", &[("parent", base.clone())]);
    let axes = f("x_axis", vec![child.clone()]);
    let tree = tuple(run("native.frame_tree", vec![axes]));
    same(tree[0].clone(), world());
    let level = tuple(tree[1].clone());
    let first = tuple(level[0].clone());
    same(first[0].clone(), base);
    let grandchildren = tuple(first[1].clone());
    same(tuple(grandchildren[0].clone())[0].clone(), child);
}

#[test]
fn test_frame_origin() {
    projected(
        "AffinePoint.coordinates",
        vec![f("origin", vec![camera()])],
        [2, 3, 4],
    );
}

#[test]
fn test_frame_x_axis() {
    projected(
        "EuclideanVector.components",
        vec![f("x_axis", vec![camera()])],
        [0, 1, 0],
    );
}

#[test]
fn test_frame_y_axis() {
    projected(
        "EuclideanVector.components",
        vec![f("y_axis", vec![camera()])],
        [-1, 0, 0],
    );
}

#[test]
fn test_frame_z_axis() {
    projected(
        "EuclideanVector.components",
        vec![f("z_axis", vec![camera()])],
        [0, 0, 1],
    );
}

#[test]
fn test_frame_axis() {
    let c = camera();
    projected(
        "EuclideanVector.components",
        vec![f("axis", vec![c.clone(), Value::int(0)]), c.clone()],
        [1, 0, 0],
    );
    assert!(invoke("NativeFrame.axis", vec![c, Value::int(-1)], &[]).is_err());
}

#[test]
fn test_frame_pose_in() {
    let cam = camera();
    let child_shift = run("NativeRigidTransform.translation", vec![v([1, 0, 0])]);
    let child = frame("child", &[("parent", cam), ("pose", child_shift)]);
    same(
        apply(f("pose_in", vec![child.clone(), world()]), p([0, 0, 0])),
        p([2, 4, 4]),
    );
    same(
        apply(f("pose_in", vec![world(), child]), p([2, 4, 4])),
        p([0, 0, 0]),
    );
}

#[test]
fn test_frame_parent() {
    let cam = camera();
    let child = frame("child", &[("parent", cam.clone())]);
    same(f("parent", vec![child]), cam);
}

#[test]
fn test_frame_ancestors() {
    let cam = camera();
    let child = frame("child", &[("parent", cam.clone())]);
    let ancestors = tuple(f("ancestors", vec![child]));
    assert_eq!(ancestors.len(), 2);
    same(ancestors[0].clone(), cam);
    same(ancestors[1].clone(), world());
}
