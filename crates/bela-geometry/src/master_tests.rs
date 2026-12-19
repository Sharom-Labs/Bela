//! Native geometry contracts shared by Python and native/C API dispatch.
use super::{GArg, GVal};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error};

#[test]
fn master_point_substitution_terminates() {
    let c = Context::new();
    let p = c.pt_ints(&[0, 0]).unwrap();
    let q = c.pt_ints(&[1, 1]).unwrap();
    let circle = c.circle2(&p, &c.integer(5)).unwrap();
    assert_eq!(
        c.subs(&circle, &p, &q).unwrap().to_string(),
        "Circle(Point2D(1, 1), 5)"
    );
    assert_eq!(c.subs(&circle, &q, &p).unwrap(), circle);
}

#[test]
fn master_linear_validation_before_receiver_dispatch() {
    let c = Context::new();
    let p = c.pt_ints(&[0, 0]).unwrap();
    let q = c.pt_ints(&[1, 1]).unwrap();
    let line = c.line(&p, &q).unwrap();
    for (a, b) in [(&p, &line), (&line, &p), (&p, &q)] {
        for result in [
            c.linear_is_parallel(a, b).map(|_| ()),
            c.linear_is_perpendicular(a, b).map(|_| ()),
            c.linear_angle_between(a, b, false).map(|_| ()),
            c.linear_angle_between(a, b, true).map(|_| ()),
        ] {
            assert!(
                matches!(result, Err(Error::Type(s)) if s == "Must pass only LinearEntity objects")
            );
        }
        for method in [
            "is_parallel",
            "is_perpendicular",
            "angle_between",
            "smallest_angle_between",
        ] {
            let result = c.geom_call(
                &format!("LinearEntity.{method}"),
                &GArg::Expr(a.clone()),
                &[GArg::Expr(b.clone())],
                &[],
                None,
            );
            assert!(
                matches!(result, Err(Error::Type(s)) if s == "Must pass only LinearEntity objects")
            );
        }
    }
}

#[test]
fn master_projection_and_parallel_distances() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let origin = c.pt_ints(&[0, 0, 0]).unwrap();
    let plane = c
        .plane_normal(
            &origin,
            &[c.rational(1, 10_000_000).unwrap(), c.zero(), c.one()],
        )
        .unwrap();
    let p = c.pt_ints(&[1, 0, 0]).unwrap();
    let projected = c.plane_projection(&plane, &GArg::Expr(p)).unwrap();
    assert_eq!(
        projected.to_string(),
        "Point3D(100000000000000/100000000000001, 0, -10000000/100000000000001)"
    );
    assert!(c.plane_contains(&plane, &GArg::Expr(projected)).unwrap());
    let plane = c
        .plane_normal(&origin, &[c.zero(), c.zero(), c.one()])
        .unwrap();
    let a = GArg::Expr(c.pt_ints(&[0, 0, 1]).unwrap());
    let b = GArg::Expr(c.pt_ints(&[1, 0, 1]).unwrap());
    let segment = c.segment3d_new(&a, &b).unwrap();
    let ray = c.ray3d_new(&a, &b, &GArg::None).unwrap();
    for entity in [segment, ray] {
        assert_eq!(
            c.plane_distance(&plane, &GArg::Expr(entity)).unwrap(),
            c.one()
        );
    }
}

#[test]
fn master_centroid_none_preserved_by_native_dispatch() {
    let c = Context::new();
    let p = c.pt_ints(&[0, 0]).unwrap();
    let segment = c.segment(&p, &c.pt_ints(&[1, 1]).unwrap()).unwrap();
    assert_eq!(
        c.geom_centroid(&[p.clone(), segment.clone()]).unwrap(),
        None
    );
    let result = c
        .geom_call(
            "centroid",
            &GArg::None,
            &[GArg::Expr(p), GArg::Expr(segment)],
            &[],
            None,
        )
        .unwrap();
    assert!(matches!(result, GVal::None));
}
