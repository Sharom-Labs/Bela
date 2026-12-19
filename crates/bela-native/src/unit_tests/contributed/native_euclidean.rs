use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::{Compound, Context, Expr, Func, Special, raw::FunctionRef};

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

fn expression(v: &Value) -> &Expr {
    v.as_expr().unwrap()
}

fn int(n: i64) -> Value {
    Value::int(n)
}

fn vector(xs: &[i64]) -> Value {
    run("native.Vector", xs.iter().copied().map(int).collect())
}

fn point(xs: &[i64]) -> Value {
    run("native.Point", xs.iter().copied().map(int).collect())
}

fn declared(name: &str, domain: Value) -> Value {
    invoke(
        "native.Symbol",
        vec![Value::str(name)],
        &[("domain", domain)],
    )
    .unwrap()
}

fn unit_domain(n: i64) -> Value {
    run("native.UnitVectors", vec![int(n)])
}
fn space(n: i64) -> Value {
    run("native.EuclideanSpace", vec![int(n)])
}

fn blade() -> Value {
    run(
        "EuclideanVector.wedge",
        vec![vector(&[1, 0, 0, 0]), vector(&[0, 3, 0, 0])],
    )
}

fn dual() -> Value {
    run("Bivector.dual", vec![blade()])
}

fn scalar(value: Value, expected: i64) {
    assert_eq!(expression(&value), &core().int(expected));
}

fn native_int(value: Value, expected: i64) {
    assert!(matches!(value, Value::Int(i) if i.to_i64() == Some(expected)));
}

fn coords(value: Value, expected: &[i64]) {
    let Value::Tuple(xs) = value else {
        panic!("expected a Cartesian tuple");
    };
    assert_eq!(xs.len(), expected.len());
    for (x, k) in xs.into_iter().zip(expected.iter().copied()) {
        scalar(x, k);
    }
}

fn vector_is(value: Value, expected: &[i64]) {
    coords(run("EuclideanVector.components", vec![value]), expected);
}

fn point_is(value: Value, expected: &[i64]) {
    coords(run("AffinePoint.coordinates", vec![value]), expected);
}

fn fails(op: &str, args: Vec<Value>, message: &str) {
    let error = invoke(op, args, &[]).unwrap_err().to_string();
    assert!(error.contains(message), "{error}");
}

#[test]
fn test_spatial_vector_new() {
    vector_is(vector(&[-2, 1, 3]), &[-2, 1, 3]);
    fails("native.Vector", vec![], "positive integer");
}

#[test]
fn test_spatial_point_new() {
    point_is(point(&[-2, 0]), &[-2, 0]);
    fails("native.Point", vec![Value::Expr(core().oo())], "finite");
}

#[test]
fn test_spatial_unit_vectors() {
    let domain = unit_domain(2);
    assert!(
        core()
            .set_in(expression(&domain), expression(&vector(&[-1, 0])))
            .unwrap()
    );
    assert!(
        !core()
            .set_in(expression(&domain), expression(&vector(&[-1, 2])))
            .unwrap()
    );
}

#[test]
fn test_spatial_euclidean_space() {
    let domain = space(2);
    assert!(
        core()
            .set_in(expression(&domain), expression(&point(&[-1, 0])))
            .unwrap()
    );
    assert!(
        !core()
            .set_in(expression(&domain), expression(&point(&[-1, 2, 0])))
            .unwrap()
    );
}

#[test]
fn test_spatial_dot() {
    scalar(
        run(
            "EuclideanVector.dot",
            vec![vector(&[2, 5]), vector(&[-3, 2])],
        ),
        4,
    );
    scalar(
        {
            let n = declared("dot_unit", unit_domain(3));
            run("EuclideanVector.dot", vec![n.clone(), n])
        },
        1,
    );
}

#[test]
fn test_spatial_inner() {
    let n = run(
        "native.Vector",
        vec![Value::Expr(core().special(Special::ImaginaryUnit))],
    );
    scalar(run("EuclideanVector.inner", vec![n.clone(), n]), 1);
}

#[test]
fn test_spatial_cross() {
    vector_is(
        run(
            "EuclideanVector.cross",
            vec![vector(&[2, 0, 0]), vector(&[0, 0, 3])],
        ),
        &[0, -6, 0],
    );
}

#[test]
fn test_spatial_wedge() {
    let value = run(
        "EuclideanVector.wedge",
        vec![vector(&[2, 1]), vector(&[4, 5])],
    );
    coords(run("Bivector.components", vec![value]), &[6]);
}

#[test]
fn test_spatial_outer() {
    let value = run(
        "EuclideanVector.outer",
        vec![vector(&[2, 3]), vector(&[-2])],
    );
    let expected = run(
        "native.Matrix",
        vec![Value::List(vec![
            Value::List(vec![int(-4)]),
            Value::List(vec![int(-6)]),
        ])],
    );
    assert_eq!(expression(&value), expression(&expected));
}

#[test]
fn test_spatial_distance() {
    scalar(
        run(
            "AffinePoint.distance",
            vec![point(&[0, 0]), point(&[-3, 4])],
        ),
        5,
    );
}

#[test]
fn test_spatial_midpoint() {
    point_is(
        run(
            "AffinePoint.midpoint",
            vec![point(&[-4, 2]), point(&[2, 4])],
        ),
        &[-1, 3],
    );
}

#[test]
fn test_spatial_dual() {
    let b = run(
        "EuclideanVector.wedge",
        vec![vector(&[0, -2]), vector(&[3, 0])],
    );
    scalar(run("Bivector.dual", vec![b]), 6);
}

#[test]
fn test_spatial_norm() {
    scalar(
        invoke(
            "EuclideanVector.norm",
            vec![vector(&[-4, -2])],
            &[("p", int(1))],
        )
        .unwrap(),
        6,
    );
}

#[test]
fn test_spatial_normalize() {
    vector_is(
        run("EuclideanVector.normalize", vec![vector(&[-3, 0])]),
        &[-1, 0],
    );
    fails(
        "EuclideanVector.normalize",
        vec![vector(&[0])],
        "zero vector",
    );
}

#[test]
fn test_spatial_lerp() {
    point_is(
        run(
            "AffinePoint.lerp",
            vec![point(&[1, 6]), point(&[3, 5]), int(2)],
        ),
        &[5, 4],
    );
}

#[test]
fn test_spatial_expand() {
    let u = declared("expand_unit", unit_domain(2));
    let d = run("EuclideanVector.dot", vec![u.clone(), vector(&[2, 3])]);
    let value = run("native.expand", vec![d, Value::str("components")]);
    let x = run("EuclideanVector.__getitem__", vec![u.clone(), int(0)]);
    let y = run("EuclideanVector.__getitem__", vec![u, int(1)]);
    let c = core();
    let expected = c
        .add([
            c.mul([c.int(2), expression(&x).clone()]).unwrap(),
            c.mul([c.int(3), expression(&y).clone()]).unwrap(),
        ])
        .unwrap();
    assert_eq!(expression(&value), &expected);
}

#[test]
fn test_spatial_elementwise() {
    let f = Value::Function(FunctionRef::Builtin(Func::Abs));
    vector_is(
        run("native.elementwise", vec![f, vector(&[-3, 2])]),
        &[3, 2],
    );
}

#[test]
fn test_spatial_holes() {
    let k = core().symbol("k");
    let partial = run(
        "EuclideanVector.__truediv__",
        vec![vector(&[2, 3]), Value::Expr(k.clone())],
    );
    let condition = run("native.defined_when", vec![partial]);
    assert_eq!(
        expression(&condition),
        &core()
            .relational(Compound::Unequality, &k, &core().zero())
            .unwrap()
    );
}

#[test]
fn test_spatial_domain() {
    let u = declared("domain_unit", unit_domain(3));
    let coordinate = run("EuclideanVector.__getitem__", vec![u, int(0)]);
    let domain = run("VectorComponent.domain", vec![coordinate]);
    let c = core();
    assert_eq!(
        expression(&domain),
        &c.interval(&c.int(-1), &c.one(), false, false).unwrap()
    );
}

#[test]
fn test_spatial_simplify() {
    let u = declared("simplify_unit", unit_domain(2));
    let Value::Tuple(xs) = run("EuclideanVector.components", vec![u]) else {
        panic!("expected coordinates");
    };
    let c = core();
    let sum = c
        .add(xs.iter().map(|x| c.pow(expression(x), &c.int(2)).unwrap()))
        .unwrap();
    scalar(run("native.simplify", vec![Value::Expr(sum)]), 1);
}

#[test]
fn test_spatial_filled() {
    vector_is(run("EuclideanVector.filled", vec![int(5), int(2)]), &[5, 5]);
    vector_is(
        run(
            "EuclideanVector.filled",
            vec![Value::List(vec![int(1), int(-1)]), int(3)],
        ),
        &[1, -1, 1],
    );
    fails(
        "EuclideanVector.filled",
        vec![Value::str("a"), int(2)],
        "not a string",
    );
}

#[test]
fn test_spatial_covector_and_vector_do_not_add() {
    let n = run(
        "NativePlane.normal",
        vec![
            invoke(
                "native.Plane",
                vec![],
                &[("point", point(&[0, 0, 0])), ("normal", vector(&[1, 1, 0]))],
            )
            .unwrap(),
        ],
    );
    fails(
        "EuclideanVector.__add__",
        vec![n.clone(), vector(&[1, 0, 0])],
        "covector and a vector",
    );
    fails(
        "AffinePoint.__add__",
        vec![point(&[0, 0, 0]), n],
        "covector",
    );
}

#[test]
fn test_spatial_substitute_keeps_vector_replacements() {
    let u = declared("substitute_unit", unit_domain(3));
    let d = run("EuclideanVector.dot", vec![u.clone(), vector(&[1, 2, 3])]);
    let replacements = Value::Dict(vec![(u, vector(&[0, 1, 0]))]);
    scalar(run("native.substitute", vec![d, replacements]), 2);
}

#[test]
fn test_spatial_v_item() {
    scalar(
        run("EuclideanVector.__getitem__", vec![vector(&[4, 1]), int(1)]),
        1,
    );
}

#[test]
fn test_spatial_p_item() {
    scalar(
        run("AffinePoint.__getitem__", vec![point(&[4, -1]), int(1)]),
        -1,
    );
}

#[test]
fn test_spatial_b_item() {
    scalar(run("Bivector.__getitem__", vec![blade(), int(0)]), 3);
}

#[test]
fn test_spatial_x_item() {
    scalar(run("ExteriorDual.__getitem__", vec![dual(), int(5)]), 3);
}

#[test]
fn test_spatial_v_components() {
    let n = declared("components_unit", unit_domain(2));
    let value = run("EuclideanVector.components", vec![n.clone()]);
    let Value::Tuple(xs) = value else {
        panic!("expected Cartesian components");
    };
    assert_eq!(
        core()
            .subs(
                expression(&xs[1]),
                expression(&n),
                expression(&vector(&[0, -1]))
            )
            .unwrap(),
        core().int(-1)
    );
}

#[test]
fn test_spatial_p_coordinates() {
    let p = point(&[2, -1]);
    let q = run("AffinePoint.__add__", vec![p, vector(&[1, 4])]);
    point_is(q, &[3, 3]);
}

#[test]
fn test_spatial_b_components() {
    coords(
        run("Bivector.components", vec![blade()]),
        &[3, 0, 0, 0, 0, 0],
    );
}

#[test]
fn test_spatial_x_components() {
    coords(
        run("ExteriorDual.components", vec![dual()]),
        &[0, 0, 0, 0, 0, 3],
    );
}

#[test]
fn test_spatial_v_dimension() {
    native_int(
        run(
            "EuclideanVector.dimension",
            vec![declared("dimension_unit", unit_domain(5))],
        ),
        5,
    );
}

#[test]
fn test_spatial_p_dimension() {
    native_int(
        run(
            "AffinePoint.dimension",
            vec![declared("dimension_point", space(6))],
        ),
        6,
    );
}

#[test]
fn test_spatial_b_dimension() {
    native_int(run("Bivector.dimension", vec![blade()]), 4);
}

#[test]
fn test_spatial_x_dimension() {
    native_int(run("ExteriorDual.dimension", vec![dual()]), 4);
}

#[test]
fn test_spatial_b_grade() {
    native_int(run("Bivector.grade", vec![blade()]), 2);
}

#[test]
fn test_spatial_x_grade() {
    let b = run(
        "EuclideanVector.wedge",
        vec![vector(&[0, 0, 1, 0, 0]), vector(&[0, 0, 0, 1, 0])],
    );
    native_int(
        run("ExteriorDual.grade", vec![run("Bivector.dual", vec![b])]),
        3,
    );
}

#[test]
fn test_spatial_v_add() {
    vector_is(
        run(
            "EuclideanVector.__add__",
            vec![vector(&[3, 7]), vector(&[-1, -2])],
        ),
        &[2, 5],
    );
}

#[test]
fn test_spatial_v_radd() {
    point_is(
        run("EuclideanVector.__radd__", vec![vector(&[-2]), point(&[7])]),
        &[5],
    );
}

#[test]
fn test_spatial_v_sub() {
    vector_is(
        run(
            "EuclideanVector.__sub__",
            vec![vector(&[1, 4]), vector(&[-2, 2])],
        ),
        &[3, 2],
    );
}

#[test]
fn test_spatial_v_rsub() {
    point_is(
        run("EuclideanVector.__rsub__", vec![vector(&[-2]), point(&[7])]),
        &[9],
    );
}

#[test]
fn test_spatial_v_mul() {
    vector_is(
        run("EuclideanVector.__mul__", vec![vector(&[-2, 1]), int(3)]),
        &[-6, 3],
    );
}

#[test]
fn test_spatial_v_rmul() {
    vector_is(
        run("EuclideanVector.__rmul__", vec![vector(&[-2, 1]), int(-4)]),
        &[8, -4],
    );
}

#[test]
fn test_spatial_v_div() {
    vector_is(
        run(
            "EuclideanVector.__truediv__",
            vec![vector(&[-8, 2]), int(2)],
        ),
        &[-4, 1],
    );
}

#[test]
fn dot_of_nonorthogonal_vectors_is_bilinear() {
    scalar(
        run(
            "EuclideanVector.dot",
            vec![vector(&[1, 3]), vector(&[4, -2])],
        ),
        -2,
    );
}

#[test]
fn test_spatial_p_add() {
    point_is(
        run(
            "AffinePoint.__add__",
            vec![point(&[1, -2]), vector(&[2, -1])],
        ),
        &[3, -3],
    );
}

#[test]
fn test_spatial_p_radd() {
    point_is(
        run("AffinePoint.__radd__", vec![point(&[5]), vector(&[6])]),
        &[11],
    );
}

#[test]
fn test_spatial_p_sub() {
    vector_is(
        run(
            "AffinePoint.__sub__",
            vec![point(&[1, -2]), point(&[3, -6])],
        ),
        &[-2, 4],
    );
}

#[test]
fn test_spatial_p_rsub() {
    vector_is(
        run(
            "AffinePoint.__rsub__",
            vec![point(&[1, -2]), point(&[3, -6])],
        ),
        &[2, -4],
    );
}

#[test]
fn test_spatial_p_mul() {
    fails(
        "AffinePoint.__mul__",
        vec![point(&[1]), int(2)],
        "cannot multiply a point",
    );
}

#[test]
fn test_spatial_p_rmul() {
    fails(
        "AffinePoint.__rmul__",
        vec![point(&[1]), int(2)],
        "cannot multiply a point",
    );
}

#[test]
fn test_spatial_p_div() {
    fails(
        "AffinePoint.__truediv__",
        vec![point(&[1]), int(2)],
        "points can't be scaled",
    );
}

#[test]
fn test_spatial_v_neg() {
    vector_is(
        run("EuclideanVector.__neg__", vec![vector(&[-2, 1])]),
        &[2, -1],
    );
}

#[test]
fn test_spatial_v_abs() {
    fails(
        "EuclideanVector.__abs__",
        vec![vector(&[1, 2])],
        "vector.norm() or elementwise",
    );
}

#[test]
fn a_matrix_multiplies_a_vector_from_the_left() {
    let c = core();
    let m = bela_core::matrix_node::from_matrix(
        c,
        &bela_core::matrix_data::Matrix::new(1, 2, vec![c.int(-3), c.int(2)]),
    );
    vector_is(
        run(
            "EuclideanVector.__rmul__",
            vec![vector(&[7, 5]), Value::Expr(m)],
        ),
        &[-11],
    );
}

#[test]
fn test_spatial_b_norm() {
    let b = run(
        "EuclideanVector.wedge",
        vec![vector(&[3, 0]), vector(&[0, -2])],
    );
    scalar(run("Bivector.norm", vec![b]), 6);
}

#[test]
fn test_spatial_x_norm() {
    let b = run(
        "EuclideanVector.wedge",
        vec![vector(&[3, 0, 0, 0]), vector(&[0, -2, 0, 0])],
    );
    let x = run("Bivector.dual", vec![b]);
    scalar(run("ExteriorDual.norm", vec![x]), 6);
}

#[test]
fn test_spatial_x_dual() {
    let b = blade();
    let x = run("Bivector.dual", vec![b.clone()]);
    assert_eq!(
        expression(&run("ExteriorDual.dual", vec![x])),
        expression(&b)
    );
}

#[test]
fn test_spatial_slerp() {
    let t = Value::Expr(core().rational(1, 2).unwrap());
    let middle = run(
        "EuclideanVector.slerp",
        vec![vector(&[1, 0]), vector(&[0, 1]), t],
    );
    scalar(run("EuclideanVector.dot", vec![middle.clone(), middle]), 1);
}

#[test]
fn test_spatial_vector_lerp() {
    vector_is(
        run(
            "EuclideanVector.lerp",
            vec![vector(&[1, 6]), vector(&[3, 5]), int(2)],
        ),
        &[5, 4],
    );
}

#[test]
fn test_spatial_reflect() {
    vector_is(
        run(
            "EuclideanVector.reflect",
            vec![vector(&[1, -2]), vector(&[0, -3])],
        ),
        &[1, 2],
    );
}

#[test]
fn test_spatial_refract() {
    let input = || vec![vector(&[6, -8]), vector(&[0, 1])];
    let refract = |from| {
        invoke(
            "EuclideanVector.refract",
            input(),
            &[("from_index", int(from)), ("to_index", int(3))],
        )
    };
    vector_is(refract(4).unwrap(), &[8, -6]);
    let error = refract(6).unwrap_err();
    assert_eq!(
        crate::exception_class(&error),
        Some("TotalInternalReflectionError")
    );
}

#[test]
fn test_spatial_vector_from_formula() {
    let c = core();
    let i = c.int_symbol("idx").unwrap();
    let body = c.add([i.clone(), c.int(2)]).unwrap();
    let lambda = Value::Expr(c.lambda1(&i, &body).unwrap());
    let value = run("EuclideanVector.from_formula", vec![int(4), lambda]);
    assert_eq!(value.as_expr(), vector(&[2, 3, 4, 5]).as_expr());
}
