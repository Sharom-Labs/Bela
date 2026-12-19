use crate::objects::geometry_methods::*;
use crate::objects::{call, method, to_expr};
#[allow(unused_imports)]
use crate::prelude::*;

fn point(c: &Context, x: i64, y: i64) -> Value {
    call(c, "Point2D", &[Value::Int(x), Value::Int(y)], &[]).unwrap()
}

#[test]
fn keyword_defaults_fields_and_negative_indices() {
    let c = Context::new();
    let p = point(&c, 1, 2);
    let r = method(&c, &p, "scale", &[], &[("y".into(), Value::Int(3))]).unwrap();
    assert_eq!(
        to_expr(&c, &r).unwrap().unwrap().to_string(),
        "Point2D(1, 6)"
    );
    for (name, want) in [("x", "1"), ("y", "2")] {
        let r = method(&c, &p, name, &[], &[]).unwrap();
        assert_eq!(to_expr(&c, &r).unwrap().unwrap().to_string(), want);
    }
    assert!(matches!(method(&c,&p,"coordinates",&[],&[]).unwrap(),Value::Tuple(v) if v.len()==2));
    let last = method(&c, &p, "__getitem__", &[Value::Int(-1)], &[]).unwrap();
    assert_eq!(to_expr(&c, &last).unwrap().unwrap().to_string(), "2");
    assert!(matches!(
        method(&c, &p, "__getitem__", &[Value::Int(2)], &[]),
        Err(Error::Index(_))
    ));
}

#[test]
fn signature_errors_match_python_binding() {
    let c = Context::new();
    let p = point(&c, 0, 0);
    let checks = [
        (
            "distance",
            vec![],
            vec![],
            "Point.distance() missing 1 required positional argument: 'other'",
        ),
        (
            "distance",
            vec![p.clone(), p.clone()],
            vec![],
            "Point.distance() takes 2 positional arguments but 3 were given",
        ),
        (
            "distance",
            vec![p.clone()],
            vec![("other".into(), p.clone())],
            "Point.distance() got multiple values for argument 'other'",
        ),
        (
            "scale",
            vec![],
            vec![("bad".into(), Value::Int(1))],
            "Point2D.scale() got an unexpected keyword argument 'bad'",
        ),
        (
            "scale",
            vec![],
            vec![("x".into(), Value::Int(1)), ("x".into(), Value::Int(2))],
            "Point2D.scale() got multiple values for keyword argument 'x'",
        ),
    ];
    for (name, args, kw, want) in checks {
        let err = method(&c, &p, name, &args, &kw).unwrap_err();
        assert!(matches!(&err, Error::Type(s) if s == want), "{err}");
    }
}

#[test]
fn variadic_and_non_self_receiver_names() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let p = point(&c, 0, 0);
    let q = point(&c, 1, 1);
    let r = point(&c, 2, 2);
    assert!(matches!(
        method(&c, &p, "is_collinear", &[q.clone(), r.clone()], &[]).unwrap(),
        Value::Bool(true)
    ));
    let l = call(&c, "Line2D", &[p, q], &[]).unwrap();
    let m = call(&c, "Line2D", &[r, point(&c, 3, 3)], &[]).unwrap();
    assert!(matches!(
        method(&c, &l, "is_parallel", &[], &[("l2".into(), m)]).unwrap(),
        Value::Bool(true)
    ));
}

#[test]
fn stateful_calls_commit_to_the_instance_and_return_none() {
    let c = Context::new();
    let polygon = call(
        &c,
        "RegularPolygon",
        &[point(&c, 0, 0), Value::Int(1), Value::Int(4)],
        &[],
    )
    .unwrap();
    let before = to_expr(&c, &polygon).unwrap().unwrap();
    assert!(matches!(
        method(&c, &polygon, "spin", &[Value::Int(1)], &[]).unwrap(),
        Value::None
    ));
    let after = to_expr(&c, &polygon).unwrap().unwrap();
    assert_eq!(before.args()[3], c.int(0));
    assert_eq!(after.args()[3], c.int(1));
}

#[test]
fn structural_members_and_class_overrides_precede_basic() {
    let c = Context::new();
    let p = point(&c, 0, 0);
    let q = point(&c, 1, 1);
    let line = call(&c, "Line2D", &[p.clone(), q.clone()], &[]).unwrap();
    let Value::Tuple(points) = method(&c, &line, "points", &[], &[]).unwrap() else {
        panic!("points must preserve the Python tuple type");
    };
    assert_eq!(points.len(), 2);
    assert_eq!(to_expr(&c, &points[0]).unwrap(), to_expr(&c, &p).unwrap());
    assert_eq!(to_expr(&c, &points[1]).unwrap(), to_expr(&c, &q).unwrap());
    let t = c.symbol("t");
    let curve = call(
        &c,
        "Curve",
        &[
            Value::Tuple(vec![
                Value::Expr(t.clone()),
                Value::Expr(c.pow(&t, &c.int(2)).unwrap()),
            ]),
            Value::Tuple(vec![Value::Expr(t), Value::Int(0), Value::Int(1)]),
        ],
        &[],
    )
    .unwrap();
    assert!(
        matches!(method(&c, &curve, "free_symbols", &[], &[]).unwrap(), Value::Set(v) if v.is_empty())
    );
}

#[test]
fn structural_aliases_and_constructor_arguments() {
    let c = Context::new();
    let p = point(&c, 1, 2);
    let ray = call(&c, "Ray2D", &[p.clone(), point(&c, 3, 4)], &[]).unwrap();
    assert_eq!(
        to_expr(&c, &method(&c, &ray, "source", &[], &[]).unwrap()).unwrap(),
        to_expr(&c, &p).unwrap()
    );
    let polygon = call(
        &c,
        "RegularPolygon",
        &[p, Value::Int(2), Value::Int(4)],
        &[],
    )
    .unwrap();
    for (name, target) in [
        ("circumcenter", "center"),
        ("circumradius", "radius"),
        ("inradius", "apothem"),
    ] {
        assert_eq!(
            to_expr(&c, &method(&c, &polygon, name, &[], &[]).unwrap()).unwrap(),
            to_expr(&c, &method(&c, &polygon, target, &[], &[]).unwrap()).unwrap()
        );
    }
    method(&c, &polygon, "spin", &[Value::Expr(c.symbol("angle"))], &[]).unwrap();
    let Value::Tuple(args) = method(&c, &polygon, "__getnewargs__", &[], &[]).unwrap() else {
        panic!("constructor args must be a Python tuple")
    };
    assert_eq!(args.len(), 4);
    assert_eq!(to_expr(&c, &args[3]).unwrap(), Some(c.symbol("angle")));
}

#[test]
fn inherited_inequality_uses_native_polygon_equality_and_binding() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let p = point(&c, 0, 0);
    let q = point(&c, 2, 0);
    let r = point(&c, 0, 2);
    let a = call(&c, "Triangle", &[p.clone(), q.clone(), r.clone()], &[]).unwrap();
    let b = call(&c, "Triangle", &[q.clone(), p.clone(), r], &[]).unwrap();
    assert!(matches!(
        method(&c, &a, "__ne__", &[b], &[]).unwrap(),
        Value::Bool(false)
    ));
    assert!(matches!(
        method(&c, &a, "__ne__", &[], &[("o".into(), a.clone())]).unwrap(),
        Value::Bool(false)
    ));
    for other in [
        p.clone(),
        Value::None,
        Value::List(vec![]),
        Value::Str("Triangle".into()),
    ] {
        assert!(matches!(
            method(&c, &a, "__ne__", &[other], &[]).unwrap(),
            Value::Bool(true)
        ));
    }
    let err = method(&c, &p, "__ne__", &[], &[]).unwrap_err();
    assert!(
        matches!(err, Error::Type(s) if s == "GeometryEntity.__ne__() missing 1 required positional argument: 'o'")
    );
    let polygon = call(
        &c,
        "RegularPolygon",
        &[p, Value::Int(2), Value::Int(4)],
        &[],
    )
    .unwrap();
    let original = method(&c, &polygon, "copy", &[], &[]).unwrap();
    method(&c, &polygon, "spin", &[Value::Expr(c.integer(1))], &[]).unwrap();
    assert!(matches!(
        method(&c, &polygon, "__ne__", &[original], &[]).unwrap(),
        Value::Bool(true)
    ));
}

#[test]
fn structural_argument_iteration_metadata_uses_native_iterator_transport() {
    let c = Context::new();
    let p = call(
        &c,
        "Point",
        &[Value::Int(0), Value::Int(1), Value::Int(2), Value::Int(3)],
        &[],
    )
    .unwrap();
    let e = to_expr(&c, &p).unwrap().unwrap();
    let iterator = dispatch(&c, &e, "__iter__", &[], &[]).unwrap().unwrap();
    assert_eq!(iterator.type_name().unwrap(), "tuple_iterator");
    for index in 0..4 {
        let value = crate::objects::next_value(&c, &iterator).unwrap().unwrap();
        assert_eq!(to_expr(&c, &value).unwrap().unwrap(), c.integer(index));
    }
    assert!(crate::objects::next_value(&c, &iterator).unwrap().is_none());
}

#[test]
fn inherited_dimension_properties_and_public_constants_keep_native_types() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for dim in [2, 3, 4, 8, 32] {
        let start = call(
            &c,
            "Point",
            &(0..dim).map(Value::Int).collect::<Vec<_>>(),
            &[],
        )
        .unwrap();
        let end = call(
            &c,
            "Point",
            &(1..=dim).map(Value::Int).collect::<Vec<_>>(),
            &[],
        )
        .unwrap();
        assert!(matches!(
            method(&c, &start, "is_Point", &[], &[]).unwrap(),
            Value::Bool(true)
        ));
        for class in ["Line", "Ray", "Segment"] {
            let entity = call(&c, class, &[start.clone(), end.clone()], &[]).unwrap();
            assert!(
                matches!(method(&c, &entity, "ambient_dimension", &[], &[]).unwrap(), Value::Int(n) if n == dim)
            );
        }
    }
    let origin = point(&c, 0, 0);
    let line = call(&c, "Line", &[origin, point(&c, 2, 0)], &[]).unwrap();
    let parabola = call(&c, "Parabola", &[point(&c, 0, 2), line], &[]).unwrap();
    let eccentricity = method(&c, &parabola, "eccentricity", &[], &[]).unwrap();
    assert!(matches!(&eccentricity, Value::Expr(e) if e == &c.one()));
    assert_eq!(eccentricity.type_name().unwrap(), "One");
    let p = call(
        &c,
        "Point3D",
        &[Value::Int(0), Value::Int(0), Value::Int(0)],
        &[],
    )
    .unwrap();
    let normal = Value::Tuple(vec![Value::Int(0), Value::Int(0), Value::Int(1)]);
    let plane = call(&c, "Plane", &[p], &[("normal_vector".into(), normal)]).unwrap();
    assert!(matches!(
        method(&c, &plane, "ambient_dimension", &[], &[]).unwrap(),
        Value::Int(3)
    ));
    let err = method(&c, &plane, "ambient_dimension", &[Value::Int(0)], &[]).unwrap_err();
    assert!(
        matches!(err, Error::Type(s) if s == "Plane.ambient_dimension() takes 1 positional argument but 2 were given")
    );
}

#[test]
fn receiver_keywords_and_keyword_conflicts_precede_positional_excess() {
    let c = Context::new();
    let parameters = [p("l2", D::Required)];
    let signature = sig(
        "LinearEntity",
        "is_parallel",
        "LinearEntity.is_parallel",
        &parameters,
        false,
        true,
        Plan::Unsupported,
    )
    .with_receiver(Some("l1"));
    let args = vec![Value::Int(0); 3];
    assert!(
        matches!(bind(&c, &signature, &args, &[("l1".into(), Value::Int(0))]), Err(Error::Type(s)) if s == "LinearEntity.is_parallel() got multiple values for argument 'l1'")
    );
    assert!(
        matches!(bind(&c, &signature, &args, &[("self".into(), Value::Int(0))]), Err(Error::Type(s)) if s == "LinearEntity.is_parallel() got an unexpected keyword argument 'self'")
    );
    assert!(
        matches!(bind(&c, &signature, &args, &[("l2".into(), Value::Int(0))]), Err(Error::Type(s)) if s == "LinearEntity.is_parallel() got multiple values for argument 'l2'")
    );
    let static_parameters = [p("self", D::Required)];
    let static_signature = sig(
        "Shape",
        "f",
        "Shape.f",
        &static_parameters,
        false,
        false,
        Plan::Unsupported,
    );
    assert!(
        bind(
            &c,
            &static_signature,
            &[],
            &[("self".into(), Value::Int(1))]
        )
        .is_ok()
    );
    assert!(
        matches!(validate_variadic_method(&c, "DenseNDimArray.reshape", &args, &[("self".into(), Value::Int(0))]), Err(Error::Type(s)) if s == "DenseNDimArray.reshape() got multiple values for argument 'self'")
    );
}
