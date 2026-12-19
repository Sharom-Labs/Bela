//! geometry object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::*;

#[test]
fn native_methods_preserve_result_types() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let p = point(&c, 0, 0);
    let q = point(&c, 3, 4);
    let r = method(&c, &p, "distance", std::slice::from_ref(&q), &[]).unwrap();
    assert_eq!(to_expr(&c, &r).unwrap().unwrap().to_string(), "5");
    assert!(matches!(method(&c, &p, "bounds", &[], &[]).unwrap(), Value::Tuple(v) if v.len() == 4));
    assert!(matches!(
        method(&c, &p, "ambient_dimension", &[], &[]).unwrap(),
        Value::Int(2)
    ));
    let line = call(&c, "Line2D", &[p, q.clone()], &[]).unwrap();
    let dict = method(
        &c,
        &line,
        "parameter_value",
        &[q, Value::Expr(c.symbol("t"))],
        &[],
    )
    .unwrap();
    assert!(matches!(dict, Value::Dict(v) if v.len() == 1));
    let interval = method(&c, &line, "plot_interval", &[Value::Str("u".into())], &[]).unwrap();
    assert!(matches!(interval, Value::List(v) if v.len() == 3));
}

#[test]
fn mutable_polygon_aliases_and_copies_are_distinct_from_dag_snapshots() {
    let c = Context::new();
    let p = call(&c, "Point2D", &[Value::Int(0), Value::Int(0)], &[]).unwrap();
    let polygon = call(
        &c,
        "RegularPolygon",
        &[p, Value::Int(1), Value::Int(4)],
        &[],
    )
    .unwrap();
    assert!(matches!(polygon, Value::Object(_)));
    let alias = polygon.clone();
    let container = Value::Tuple(vec![alias.clone()]);
    let copy = method(&c, &polygon, "copy", &[], &[]).unwrap();
    let initial = to_expr(&c, &polygon).unwrap().unwrap();
    let angle = c.symbol("angle");
    assert!(matches!(
        method(
            &c,
            &polygon,
            "spin",
            &[],
            &[("angle".into(), Value::Expr(angle.clone()))]
        )
        .unwrap(),
        Value::None
    ));
    let updated = to_expr(&c, &alias).unwrap().unwrap();
    assert_ne!(updated, initial);
    assert_eq!(updated.args()[3], angle);
    let Value::Tuple(items) = container else {
        unreachable!()
    };
    assert_eq!(to_expr(&c, &items[0]).unwrap().unwrap(), updated);
    assert_eq!(to_expr(&c, &copy).unwrap().unwrap(), initial);
    assert!(matches!(
        method(&c, &polygon, "spin", &[], &[]),
        Err(Error::Type(_))
    ));
    assert_eq!(to_expr(&c, &alias).unwrap().unwrap(), updated);
    let foreign = Context::new();
    assert!(matches!(
        method(
            &c,
            &polygon,
            "spin",
            &[Value::Expr(foreign.symbol("bad"))],
            &[]
        ),
        Err(Error::ContextMismatch)
    ));
    assert_eq!(to_expr(&c, &alias).unwrap().unwrap(), updated);
    let free = method(&c, &polygon, "free_symbols", &[], &[]).unwrap();
    assert!(matches!(free, Value::Set(v) if v.len() == 1));
}

#[test]
fn mutable_polygon_failed_operations_are_atomic() {
    let c = Context::new();
    let p = call(&c, "Point2D", &[Value::Int(0), Value::Int(0)], &[]).unwrap();
    let polygon = call(
        &c,
        "RegularPolygon",
        &[p, Value::Int(1), Value::Int(4)],
        &[],
    )
    .unwrap();
    let original = to_expr(&c, &polygon).unwrap();
    for bad in [Value::None, Value::Str("bad".into())] {
        assert!(matches!(
            method(&c, &polygon, "spin", &[bad], &[]),
            Err(Error::Type(_))
        ));
        assert_eq!(to_expr(&c, &polygon).unwrap(), original);
    }
    // A raw immutable DAG is not a mutable object even if its class matches.
    assert!(matches!(
        method(
            &c,
            &Value::Expr(original.unwrap()),
            "spin",
            &[Value::Int(1)],
            &[]
        ),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn every_point_dimension_has_reusable_owned_tuple_iterators() {
    let c = Context::new();
    for dim in [2, 3, 4, 8, 32] {
        let args = (0..dim).map(Value::Int).collect::<Vec<_>>();
        let point = call(&c, "Point", &args, &[]).unwrap();
        let cursor = iter_value(&c, &point).unwrap();
        assert_eq!(cursor.type_name().unwrap(), "tuple_iterator");
        let alias = method(&c, &cursor, "__iter__", &[], &[]).unwrap();
        let fresh = method(&c, &point, "__iter__", &[], &[]).unwrap();
        let err = method(&c, &point, "__iter__", &[Value::Int(0)], &[]).unwrap_err();
        assert!(
            matches!(err, Error::Type(s) if s == "Point.__iter__() takes 1 positional argument but 2 were given")
        );
        let foreign = Context::new();
        assert!(matches!(
            next_value(&foreign, &cursor),
            Err(Error::ContextMismatch)
        ));
        drop(point);
        for index in 0..dim {
            let item = next_value(&c, if index % 2 == 0 { &alias } else { &cursor })
                .unwrap()
                .unwrap();
            assert_eq!(to_expr(&c, &item).unwrap().unwrap(), c.integer(index));
        }
        for iterator in [&cursor, &alias] {
            assert!(next_value(&c, iterator).unwrap().is_none());
            assert!(matches!(
                method(&c, iterator, "__next__", &[], &[]),
                Err(Error::StopIteration)
            ));
        }
        assert_eq!(
            to_expr(&c, &next_value(&c, &fresh).unwrap().unwrap())
                .unwrap()
                .unwrap(),
            c.zero()
        );
    }
}
