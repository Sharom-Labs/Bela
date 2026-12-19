use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::{Context, Expr, matrix_data::Matrix, matrix_node::from_matrix};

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

fn call(op: &str, args: Vec<Value>) -> Value {
    invoke(op, args, &[]).unwrap()
}
fn affine_slot(op: &str, args: Vec<Value>) -> Value {
    call(&format!("NativeAffineTransform.{op}"), args)
}
fn same(a: Value, b: Value) {
    assert_eq!(a.as_expr().unwrap(), b.as_expr().unwrap());
}
fn i(n: i64) -> Value {
    Value::int(n)
}
fn coords(op: &str, xs: [i64; 3]) -> Value {
    call(op, xs.into_iter().map(i).collect())
}
fn v(xs: [i64; 3]) -> Value {
    coords("native.Vector", xs)
}
fn p(xs: [i64; 3]) -> Value {
    coords("native.Point", xs)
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
fn translate(t: Value) -> Value {
    call("NativeRigidTransform.translation", vec![t])
}
fn yaw() -> Value {
    call(
        "NativeRotation.axis_angle",
        vec![
            z(),
            Value::Expr(core().div(&core().pi(), &core().int(2)).unwrap()),
        ],
    )
}
fn rigid(r: Value, t: Value) -> Value {
    invoke(
        "native.RigidTransform",
        vec![],
        &[("rotation", r), ("translation", t)],
    )
    .unwrap()
}
fn matrix(rows: usize, data: impl IntoIterator<Item = i64>) -> Expr {
    from_matrix(
        core(),
        &Matrix::new(
            rows,
            rows,
            data.into_iter().map(|n| core().int(n)).collect(),
        ),
    )
}
/// The same entries as a native matrix, the type transforms return.
fn native(m: Expr) -> Value {
    call("native.Matrix", vec![Value::Expr(m)])
}
fn affine(m: Expr, t: Value) -> Result<Value> {
    invoke(
        "native.AffineTransform",
        vec![],
        &[("linear", Value::Expr(m)), ("translation", t)],
    )
}
fn shear() -> Value {
    affine(matrix(3, [1, 2, 0, 0, 1, 0, 0, 0, 1]), z()).unwrap()
}
fn apply(t: Value, x: Value) -> Value {
    affine_slot("__call__", vec![t, x])
}
fn compose(a: Value, b: Value) -> Value {
    affine_slot("__mul__", vec![a, b])
}
fn mirror(n: Value) -> Value {
    call("native.Reflection", vec![n])
}

#[test]
fn test_transform_se() {
    let domain = call("native.SE", vec![i(3)]);
    let t = invoke(
        "native.Symbol",
        vec![Value::str("T")],
        &[("domain", domain.clone())],
    )
    .unwrap();
    assert!(
        core()
            .set_in(domain.as_expr().unwrap(), t.as_expr().unwrap())
            .unwrap()
    );
    let inverse = affine_slot("inverse", vec![t.clone()]);
    same(apply(compose(inverse, t), p([1, 2, 3])), p([1, 2, 3]));
}

#[test]
fn test_transform_rigid() {
    let t = rigid(yaw(), z());
    same(apply(t.clone(), p([1, 0, 0])), p([0, 1, 1]));
    same(apply(t, x()), y());
}

#[test]
fn test_transform_affine() {
    same(apply(shear(), p([1, 2, 3])), p([5, 2, 4]));
    assert!(affine(matrix(3, [1, 0, 0, 0, 2, 0, 0, 0, 0]), z()).is_err());
    let linear = native(matrix(3, [1, 2, 0, 0, 1, 0, 0, 0, 1]));
    let from_native = invoke(
        "native.AffineTransform",
        vec![],
        &[("linear", linear), ("translation", z())],
    )
    .unwrap();
    same(apply(from_native, p([1, 2, 3])), p([5, 2, 4]));
}

#[test]
fn test_transform_reflection() {
    same(apply(mirror(v([7, 0, 0])), p([1, 2, 3])), p([-1, 2, 3]));
    assert!(invoke("native.Reflection", vec![v([0, 0, 0])], &[]).is_err());
}

#[test]
fn test_transform_apply() {
    let a = affine(matrix(3, [2, 0, 0, 0, 3, 0, 0, 0, 4]), z()).unwrap();
    let axial = call("EuclideanVector.cross", vec![x(), y()]);
    let result = apply(a, axial);
    let z = call("EuclideanVector.__getitem__", vec![result, i(2)]);
    same(z, Value::Expr(core().int(6)));
}

#[test]
fn test_transform_compose() {
    same(
        apply(compose(shear(), translate(y())), p([-1, 0, 4])),
        p([1, 1, 5]),
    );
    let pair = compose(mirror(v([1, 1, 0])), mirror(x()));
    assert!(invoke("NativeRotation.to_quaternion", vec![pair.clone()], &[]).is_ok());
    same(apply(pair, x()), y());
    // `*` also applies, one value or every element of a list, tuple or set.
    let t = rigid(yaw(), z());
    same(compose(t.clone(), x()), y());
    let Value::Tuple(images) = compose(t.clone(), Value::Tuple(vec![x(), p([1, 0, 0])])) else {
        panic!("a tuple maps to a tuple");
    };
    same(images[0].clone(), y());
    same(images[1].clone(), p([0, 1, 1]));
    let Value::Set(images) = compose(t.clone(), Value::Set(vec![x(), y()])) else {
        panic!("a set maps to a set");
    };
    assert_eq!(images.len(), 2);
    let raw = Value::List(vec![i(1), i(2), i(3)]);
    let error = invoke("NativeAffineTransform.__mul__", vec![t, raw], &[]).unwrap_err();
    assert!(format!("{error:?}").contains("Point(1, 2, 3)"));
}

#[test]
fn test_transform_rmul() {
    let t = rigid(yaw(), z());
    for left in [x(), p([1, 2, 3]), Value::List(vec![x()])] {
        let error =
            invoke("NativeAffineTransform.__rmul__", vec![t.clone(), left], &[]).unwrap_err();
        assert!(format!("{error:?}").contains("write T * v"));
    }
    assert!(matches!(
        affine_slot("__rmul__", vec![t, i(2)]),
        Value::NotImplemented
    ));
}

#[test]
fn test_transform_inverse() {
    let a = shear();
    let image = apply(a.clone(), p([1, 2, 3]));
    same(apply(affine_slot("inverse", vec![a]), image), p([1, 2, 3]));
}

#[test]
fn test_transform_to_homogeneous_matrix() {
    same(
        affine_slot("to_homogeneous_matrix", vec![rigid(yaw(), z())]),
        native(matrix(4, [0, -1, 0, 0, 1, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1])),
    );
}

#[test]
fn test_transform_linear() {
    same(
        affine_slot("linear", vec![rigid(yaw(), z())]),
        native(matrix(3, [0, -1, 0, 1, 0, 0, 0, 0, 1])),
    );
}

#[test]
fn test_transform_affine_translation() {
    same(affine_slot("translation", vec![yaw()]), v([0, 0, 0]));
    same(affine_slot("translation", vec![rigid(yaw(), z())]), z());
}

#[test]
fn test_transform_identity() {
    let t = call("NativeRigidTransform.identity", vec![i(3)]);
    same(apply(t, p([-3, 0, 8])), p([-3, 0, 8]));
}

#[test]
fn test_transform_translation() {
    let t = translate(v([2, 3, 4]));
    same(apply(t.clone(), p([0, 0, 0])), p([2, 3, 4]));
    same(
        call("NativeRigidTransform.translation", vec![t]),
        v([2, 3, 4]),
    );
}

#[test]
fn test_transform_rotation() {
    let t = rigid(yaw(), y());
    same(
        apply(call("NativeRigidTransform.rotation", vec![t]), x()),
        y(),
    );
}

#[test]
fn test_transform_from_reflections() {
    let r = call("NativeRotation.from_reflections", vec![x(), v([1, 1, 0])]);
    same(apply(r, x()), y());
}

#[test]
fn test_transform_to_reflections() {
    let first = mirror(y());
    let pair = invoke(
        "NativeRotation.to_reflections",
        vec![yaw()],
        &[("first", first.clone())],
    )
    .unwrap();
    let Value::Tuple(values) = pair else {
        panic!("expected a mirror pair");
    };
    same(values[0].clone(), first);
    same(
        apply(compose(values[1].clone(), values[0].clone()), x()),
        y(),
    );
}
