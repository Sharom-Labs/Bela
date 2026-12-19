//! Unit tests of `sympy.vector`'s nodes, checked against SymPy's results.
#[allow(unused_imports)]
use crate::prelude::*;

use super::coordsys::CoordSysSpec;
use super::{Family, family};
use crate::Context;
use crate::expr::Expr;

fn system(c: &Context, name: &str) -> Expr {
    c.coordsys_new(CoordSysSpec {
        name: name.into(),
        ..Default::default()
    })
    .unwrap()
}

#[test]
fn base_vectors_and_sums() {
    let c = Context::new();
    let s = system(&c, "C");
    let [i, j, k] = c.base_vectors(&s);
    assert_eq!(i.to_string(), "C.i");
    let a = c.symbol("a");
    let v = c.vec_py_add(&c.vec_py_mul(&a, &i).unwrap(), &j).unwrap();
    assert_eq!(family(&v), Some(Family::Vector));
    assert_eq!(v.to_string(), "a*C.i + C.j");
    let w = c.vec_py_add(&j, &c.vec_py_mul(&a, &i).unwrap()).unwrap();
    assert_eq!(v, w);
    assert_eq!(c.vec_py_sub(&v, &w).unwrap(), c.vector_zero());
    assert_eq!(c.cross(&i, &j).unwrap(), k);
    assert_eq!(c.dot(&v, &i).unwrap(), a);
    assert_eq!(c.vec_py_neg(&i).unwrap().to_string(), "(-1)*C.i");
    assert!(c.vec_py_mul(&i, &j).is_err());
}

#[test]
fn add_of_vectors_is_a_vector_sum() {
    let c = Context::new();
    let s = system(&c, "C");
    let [i, j, _] = c.base_vectors(&s);
    let sum = c
        .add([i.clone(), c.mul([c.integer(2), j]).unwrap()])
        .unwrap();
    assert_eq!(family(&sum), Some(Family::Vector));
    assert_eq!(sum.to_string(), "C.i + 2*C.j");
}

#[test]
fn rotations_and_express() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let n = system(&c, "N");
    let q = c.symbol("q");
    let [_, _, nk] = c.base_vectors(&n);
    let a = c
        .orient_new(
            &n,
            "A",
            &[c.axis_orienter(&q, &nk).unwrap()],
            true,
            None,
            None,
            None,
        )
        .unwrap();
    let [ai, _, _] = c.base_vectors(&a);
    let e = c.express(&ai, &n, None, false).unwrap();
    assert_eq!(e.to_string(), "(cos(q))*N.i + (sin(q))*N.j");
    let (m, mutable) = c.rotation_matrix(&a, &n).unwrap();
    assert!(!mutable);
    assert_eq!(m.data[1].to_string(), "sin(q)");
}

#[test]
fn operators() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let s = system(&c, "C");
    let [x, y, z] = c.base_scalars(&s);
    let f = c.mul([x, y, z]).unwrap();
    let g = c.gradient(&f, true).unwrap();
    assert_eq!(g.to_string(), "C.y*C.z*C.i + C.x*C.z*C.j + C.x*C.y*C.k");
    assert_eq!(c.divergence(&g, true).unwrap(), c.zero());
    assert!(c.is_conservative(&g).unwrap());
}
