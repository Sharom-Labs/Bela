//! Unit tests for sets; the Python tests compare against SymPy at length.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::{Compound, Context, Expr};

fn s(e: &Expr) -> String {
    e.to_string()
}

#[test]
fn intervals_evaluate() {
    crate::test_support::install_subsystems();
    super::install();
    let c = Context::new();
    let (zero, one, two) = (c.integer(0), c.integer(1), c.integer(2));
    assert_eq!(
        s(&c.interval(&zero, &one, false, false).unwrap()),
        "Interval(0, 1)"
    );
    assert_eq!(s(&c.interval(&one, &one, false, false).unwrap()), "{1}");
    assert_eq!(
        s(&c.interval(&two, &one, false, false).unwrap()),
        "EmptySet"
    );
    assert_eq!(
        s(&c.interval(&zero, &one, true, false).unwrap()),
        "Interval.Lopen(0, 1)"
    );
    let oo = c.special(crate::Special::Infinity);
    let r = c.interval(&zero, &oo, false, false).unwrap();
    assert_eq!(
        crate::display::srepr(&r),
        "Interval(Integer(0), oo, false, true)"
    );
}

#[test]
fn union_intersection_complement() {
    crate::test_support::install_subsystems();
    super::install();
    let c = Context::new();
    let iv = |a: i64, b: i64| {
        c.interval(&c.integer(a), &c.integer(b), false, false)
            .unwrap()
    };
    let u = c.set_union(vec![iv(0, 2), iv(1, 3)], true).unwrap();
    assert_eq!(s(&u), "Interval(0, 3)");
    let u = c.set_union(vec![iv(2, 3), iv(0, 1)], true).unwrap();
    assert_eq!(s(&u), "Union(Interval(0, 1), Interval(2, 3))");
    assert_eq!(u.args()[0], iv(0, 1));
    let i = c.set_intersection(vec![iv(0, 2), iv(1, 3)], true).unwrap();
    assert_eq!(s(&i), "Interval(1, 2)");
    let f = c.finite_set(vec![c.integer(1)], true).unwrap();
    let d = c.set_complement(&iv(0, 3), &f, true).unwrap();
    assert_eq!(s(&d), "Union(Interval.Ropen(0, 1), Interval.Lopen(1, 3))");
}

#[test]
fn membership_and_subsets() {
    crate::test_support::install_subsystems();
    super::install();
    let c = Context::new();
    let x = c.symbol("x");
    let iv = c
        .interval(&c.integer(0), &c.integer(1), false, false)
        .unwrap();
    assert_eq!(s(&c.set_contains(&iv, &x).unwrap()), "0 <= x <= 1");
    assert!(c.set_in(&iv, &c.rational(1, 2).unwrap()).unwrap());
    assert!(c.set_in(&iv, &x).is_err());
    let reals = c.set_singleton(Compound::Reals);
    assert_eq!(c.set_is_subset(&iv, &reals).unwrap(), Some(true));
    let naturals = c.set_singleton(Compound::Naturals);
    let integers = c.set_singleton(Compound::Integers);
    assert_eq!(c.set_is_subset(&naturals, &integers).unwrap(), Some(true));
    assert_eq!(c.set_is_subset(&integers, &naturals).unwrap(), Some(false));
}

#[test]
fn range_iteration_and_indexing_preserve_distinct_upstream_semantics() {
    crate::test_support::install_subsystems();
    super::install();
    let c = Context::new();
    let finite = c.range_new(&[c.int(0), c.int(3), c.int(1)]).unwrap();
    assert_eq!(c.range_getitem(&finite, 2).unwrap(), c.int(2));
    assert_eq!(c.range_getitem(&finite, 3).unwrap(), c.int(3));
    assert!(c.range_iter_item(&finite, 3).unwrap().is_none());
    let infinite = c
        .range_new(&[c.int(0), c.special(crate::Special::Infinity), c.int(1)])
        .unwrap();
    assert!(c.range_getitem(&infinite, 1).is_err());
    assert_eq!(c.range_iter_item(&infinite, 1).unwrap(), Some(c.int(1)));
    assert_eq!(c.range_iter_item(&infinite, 100).unwrap(), Some(c.int(100)));
    assert!(c.range_getitem(&infinite, -1).is_err());
}
