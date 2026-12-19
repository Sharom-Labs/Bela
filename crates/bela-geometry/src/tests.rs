//! Unit tests of `sympy.geometry`'s entities, checked against SymPy's
//! results.
#[allow(unused_imports)]
use crate::prelude::*;

use super::point::PointKw;
use super::{GArg, GeomClass, class};
use crate::Context;
use crate::expr::Expr;

fn pt(c: &Context, xs: &[i64]) -> Expr {
    c.pt_ints(xs).unwrap()
}

fn e(x: &Expr) -> GArg {
    GArg::Expr(x.clone())
}

#[test]
fn points_evaluate_and_normalize() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let p = c
        .gpoint_new(
            &[GArg::Expr(c.float(0.5)), GArg::Expr(c.integer(2))],
            &PointKw::default(),
        )
        .unwrap();
    assert_eq!(p.to_string(), "Point2D(1/2, 2)");
    let q = c
        .gpoint_new(
            &[GArg::Expr(c.float(0.5)), GArg::Expr(c.integer(2))],
            &PointKw::noeval(),
        )
        .unwrap();
    assert!(
        q.args()[0]
            .as_number()
            .is_some_and(|n| matches!(n, crate::Number::Float(_)))
    );
    assert_eq!(class(&pt(&c, &[1, 2, 3, 4])), Some(GeomClass::Point));
    let sum = c
        .point_add(&pt(&c, &[1, 2]), &GArg::Expr(pt(&c, &[3, 4, 5])))
        .unwrap();
    assert_eq!(sum.to_string(), "Point3D(4, 6, 5)");
    assert_eq!(super::take_warnings().len(), 1);
    assert!(
        c.gpoint_new(&[GArg::Expr(c.integer(1))], &PointKw::default())
            .is_err()
    );
}

#[test]
fn line_intersections() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let l1 = c.line(&pt(&c, &[0, 0]), &pt(&c, &[1, 1])).unwrap();
    let l2 = c.line(&pt(&c, &[0, 1]), &pt(&c, &[1, 0])).unwrap();
    let hit = c.linear_intersection(&l1, &e(&l2)).unwrap();
    assert_eq!(hit.len(), 1);
    assert_eq!(hit[0].to_string(), "Point2D(1/2, 1/2)");
    let s1 = c.segment(&pt(&c, &[0, 0]), &pt(&c, &[2, 0])).unwrap();
    let s2 = c.segment(&pt(&c, &[-1, 0]), &pt(&c, &[1, 0])).unwrap();
    let hit = c.linear_intersection(&s1, &e(&s2)).unwrap();
    assert_eq!(
        hit[0].to_string(),
        "Segment2D(Point2D(0, 0), Point2D(1, 0))"
    );
    assert_eq!(
        c.line_equation_xy(&l2, &c.symbol("x"), &c.symbol("y"))
            .unwrap()
            .to_string(),
        "x + y - 1"
    );
}

#[test]
fn circles_and_triangles() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let circle = c.circle2(&pt(&c, &[0, 0]), &c.integer(5)).unwrap();
    let line = c.line(&pt(&c, &[0, 0]), &pt(&c, &[1, 0])).unwrap();
    let hit = c.ellipse_intersection(&circle, &e(&line)).unwrap();
    let s: Vec<String> = hit.iter().map(ToString::to_string).collect();
    assert_eq!(s, ["Point2D(-5, 0)", "Point2D(5, 0)"]);
    let t = c
        .triangle_from_points(&[pt(&c, &[0, 0]), pt(&c, &[4, 0]), pt(&c, &[0, 3])])
        .unwrap();
    assert_eq!(c.polygon_area(&t).unwrap().to_string(), "6");
    assert_eq!(
        c.triangle_circumcenter(&t).unwrap().to_string(),
        "Point2D(2, 3/2)"
    );
    assert_eq!(
        c.triangle_incenter(&t).unwrap().to_string(),
        "Point2D(1, 1)"
    );
    // collinear vertices reduce to a segment
    let s = c
        .triangle_from_points(&[pt(&c, &[0, 0]), pt(&c, &[1, 1]), pt(&c, &[2, 2])])
        .unwrap();
    assert_eq!(class(&s), Some(GeomClass::Segment2D));
}

#[test]
fn polygons_compare_up_to_rotation() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let a = c
        .polygon(&[
            pt(&c, &[0, 0]),
            pt(&c, &[1, 0]),
            pt(&c, &[1, 1]),
            pt(&c, &[0, 1]),
        ])
        .unwrap();
    let b = c
        .polygon(&[
            pt(&c, &[1, 1]),
            pt(&c, &[0, 1]),
            pt(&c, &[0, 0]),
            pt(&c, &[1, 0]),
        ])
        .unwrap();
    assert_ne!(a, b);
    assert!(c.polygon_eq(&a, &b).unwrap());
    assert_eq!(c.polygon_perimeter(&a).unwrap().to_string(), "4");
}

#[test]
fn native_inequality_complements_canonical_geometry_equality() {
    let c = Context::new();
    let p = pt(&c, &[0, 0]);
    for other in [
        e(&p),
        e(&pt(&c, &[1, 0])),
        GArg::None,
        GArg::Str("Point2D(0, 0)".into()),
    ] {
        let eq = c
            .geom_call("__eq__", &e(&p), std::slice::from_ref(&other), &[], None)
            .unwrap();
        let ne = c.geom_call("__ne__", &e(&p), &[other], &[], None).unwrap();
        let (super::GVal::Bool(eq), super::GVal::Bool(ne)) = (eq, ne) else {
            panic!("geometry comparison must return a builtin bool");
        };
        assert_eq!(eq, !ne);
    }
}

#[test]
fn point_multiplication_normalizes_float_zero_and_checks_contexts() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let p = pt(&c, &[1, 2]);
    for factor in [c.float(0.0), c.float(-0.0)] {
        let result = c.point_mul(&p, &factor).unwrap();
        assert!(result.args().iter().all(|x| x == &c.zero()));
    }
    let foreign = Context::new();
    assert!(matches!(
        c.point_mul(&p, &foreign.one()),
        Err(crate::Error::ContextMismatch)
    ));
    assert!(matches!(
        c.point_mul(&pt(&foreign, &[1, 2]), &c.one()),
        Err(crate::Error::ContextMismatch)
    ));
}

#[test]
fn point_boolean_factors_follow_coordinate_slot_order() {
    let c = Context::new();
    let nan = c.nan();
    let all_nan = c.pt_raw(vec![nan.clone(), nan.clone()]).unwrap();
    for boolean in [c.boolean(true), c.boolean(false)] {
        assert_eq!(c.point_mul(&all_nan, &boolean).unwrap(), all_nan);
        for coordinates in [
            vec![nan.clone(), c.zero()],
            vec![c.zero(), nan.clone()],
            vec![c.symbol("x"), c.zero()],
        ] {
            let p = c.pt_raw(coordinates).unwrap();
            assert_eq!(
                c.point_mul(&p, &boolean).unwrap_err(),
                crate::Error::Type("BooleanAtom not allowed in this context.".into())
            );
        }
    }
}

#[test]
fn typed_point_multiplication_keeps_nullable_and_list_slot_errors() {
    let c = Context::new();
    let p = pt(&c, &[1, 2]);
    assert_eq!(
        c.point_mul_arg(&p, &GArg::None).unwrap_err(),
        crate::Error::Type("unsupported operand type(s) for *: 'One' and 'NoneType'".into())
    );
    assert_eq!(
        c.point_mul_arg(&p, &GArg::List(vec![GArg::None]))
            .unwrap_err(),
        crate::Error::Attribute("'list' object has no attribute 'replace'".into())
    );
    let symbolic = c.pt_raw(vec![c.symbol("x"), c.zero()]).unwrap();
    assert_eq!(
        c.point_mul_arg(&symbolic, &GArg::List(vec![])).unwrap_err(),
        crate::Error::Type("can't multiply sequence by non-int of type 'Symbol'".into())
    );
    let foreign = Context::new();
    assert!(matches!(
        c.point_mul_arg(&p, &GArg::List(vec![GArg::List(vec![e(&foreign.one())])])),
        Err(crate::Error::ContextMismatch)
    ));
    let huge = c.integer(crate::Integer::from_big(
        num_bigint::BigInt::from(10_u32).pow(100),
    ));
    let huge_point = c.pt_raw(vec![huge, c.zero()]).unwrap();
    assert_eq!(
        c.point_mul_arg(&huge_point, &GArg::List(vec![]))
            .unwrap_err(),
        crate::Error::Overflow("cannot fit 'Integer' into an index-sized integer".into())
    );
}

#[test]
fn geometry_lists_keep_sequence_constructor_and_method_semantics() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let a = GArg::List(vec![e(&c.zero()), e(&c.one())]);
    let b = GArg::List(vec![e(&c.one()), e(&c.integer(2))]);
    let p = c
        .gpoint_new(std::slice::from_ref(&a), &PointKw::default())
        .unwrap();
    assert_eq!(p, pt(&c, &[0, 1]));
    let sum = c.point_add(&p, &b).unwrap();
    assert_eq!(sum, pt(&c, &[1, 3]));
    assert_eq!(a.type_name(), "list");
    assert_eq!(GArg::Seq(vec![]).type_name(), "tuple");
}

#[test]
fn point_tuple_products_delay_constructor_validation_until_all_slots_run() {
    let c = Context::new();
    let tuple = c.tuple(&[c.one()]).unwrap();
    let mixed = c.pt_raw(vec![c.one(), c.symbol("x")]).unwrap();
    assert_eq!(
        c.point_mul(&mixed, &tuple).unwrap_err(),
        crate::Error::Type(
            "Can't multiply sequence by non-integer of type '<class 'sympy.core.symbol.Symbol'>'"
                .into()
        )
    );
    assert_eq!(
        c.point_mul(&pt(&c, &[1, 2]), &tuple).unwrap_err(),
        crate::Error::Type("Coordinates must be valid SymPy expressions.".into())
    );
    let all_nan = c.pt_raw(vec![c.nan(), c.nan()]).unwrap();
    assert_eq!(c.point_mul(&all_nan, &tuple).unwrap(), all_nan);
    let huge = c.integer(crate::Integer::from_big(
        num_bigint::BigInt::from(10_u32).pow(100),
    ));
    let later_overflow = c.pt_raw(vec![c.one(), huge]).unwrap();
    assert_eq!(
        c.point_mul(&later_overflow, &tuple).unwrap_err(),
        crate::Error::Overflow("cannot fit 'int' into an index-sized integer".into())
    );
}

#[test]
fn point_mapping_products_preserve_nullable_entries_and_hashability_order() {
    let c = Context::new();
    let p = pt(&c, &[1, 2]);
    let map = GArg::Mapping(vec![(GArg::None, GArg::None)]);
    assert_eq!(
        c.point_mul_arg(&p, &map).unwrap_err(),
        crate::Error::Type("unsupported operand type(s) for *: 'One' and 'Dict'".into())
    );
    let nan = c.pt_raw(vec![c.nan(), c.nan()]).unwrap();
    assert_eq!(c.point_mul_arg(&nan, &map).unwrap(), nan);
    let bad = GArg::Mapping(vec![(e(&c.one()), GArg::List(vec![]))]);
    assert_eq!(
        c.point_mul_arg(&nan, &bad).unwrap_err(),
        crate::Error::Type(
            "cannot use 'sympy.core.containers.Tuple' as a set element (unhashable type: 'list')"
                .into()
        )
    );
    let dict = crate::containers::dict(&c, vec![(c.one(), c.zero())]).unwrap();
    assert_eq!(c.point_mul(&nan, &dict).unwrap(), nan);
    assert_eq!(
        c.point_mul(&p, &dict).unwrap_err(),
        crate::Error::Type("unsupported operand type(s) for *: 'One' and 'Dict'".into())
    );
    let foreign = Context::new();
    let foreign_map = GArg::Mapping(vec![(GArg::None, e(&foreign.one()))]);
    assert!(matches!(
        c.point_mul_arg(&p, &foreign_map),
        Err(crate::Error::ContextMismatch)
    ));
}

#[test]
fn point_string_factors_keep_literal_types_and_native_parse_errors() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let p = pt(&c, &[1, 2]);
    assert_eq!(
        c.point_mul_arg(&p, &GArg::Str("x".into()))
            .unwrap()
            .to_string(),
        "Point2D(x, 2*x)"
    );
    assert_eq!(c.point_mul_arg(&p, &GArg::Str("(True)".into())).unwrap(), p);
    let symbolic = c.pt_raw(vec![c.symbol("x"), c.zero()]).unwrap();
    assert_eq!(
        c.point_mul_arg(&symbolic, &GArg::Str("True".into()))
            .unwrap_err(),
        crate::Error::Type("unsupported operand type(s) for *: 'Symbol' and 'bool'".into())
    );
    let error = c.point_mul_arg(&p, &GArg::Str("x+".into())).unwrap_err();
    assert!(matches!(&error, crate::Error::SympifyParse { source, line: 1, .. } if source == "x+"));
    assert_eq!(
        error.to_string(),
        "Sympify of expression 'could not parse 'x+'' failed, because of exception being raised:\nSyntaxError: invalid syntax (<string>, line 1)"
    );
}

#[test]
fn point_nested_sympification_precedes_all_coordinate_products() {
    let c = Context::new();
    let nan = c.pt_raw(vec![c.nan(), c.nan()]).unwrap();
    let tuple = GArg::Seq(vec![GArg::None, GArg::List(vec![])]);
    assert_eq!(c.point_mul_arg(&nan, &tuple).unwrap(), nan);
    let bad = GArg::Seq(vec![GArg::Str("x+".into())]);
    assert!(matches!(
        c.point_mul_arg(&nan, &bad),
        Err(crate::Error::SympifyParse { .. })
    ));
    let bad_dict = GArg::Mapping(vec![(GArg::None, GArg::List(vec![]))]);
    let list = GArg::List(vec![bad_dict]);
    assert_eq!(
        c.point_mul_arg(&nan, &list).unwrap_err(),
        crate::Error::SympifyType("list")
    );
}
