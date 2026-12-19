//! Division slots share one operation table across source and intrinsic values.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, slot};
use crate::ops::slim_po3_division_slots::*;
use crate::{Arith, Ctx, NativeHost, Op, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Context;
use bela_polys::{
    domain::{Coef, Dom},
    rings::{Gen, PolyRing, SPoly},
};
fn value(c: &Ctx<'_>, poly: &Value) -> Coef {
    let Some((_, Coef::Poly(poly))) = crate::elements::element_of(c, poly).unwrap() else {
        panic!("polynomial")
    };
    poly.evaluate_univariate(&Dom::QQ.from_int(3))
}
fn check(c: &Ctx<'_>, x: Value, twice: Value, two: Value) {
    for (operation, reflected, pair, remainder) in [
        (&EXACT, false, false, false),
        (&QUOTIENT, false, false, false),
        (&REMAINDER, false, false, true),
        (&PAIR, false, true, false),
        (&REFLECTED_EXACT, true, false, false),
        (&REFLECTED_QUOTIENT, true, false, false),
        (&REFLECTED_REMAINDER, true, false, true),
        (&REFLECTED_PAIR, true, true, false),
    ] {
        let (left, right) = if reflected {
            let rejected = run(c, operation, vec![x.clone(), twice.clone()]).unwrap();
            assert!(matches!(rejected, Value::NotImplemented));
            (two.clone(), Value::int(4))
        } else {
            (twice.clone(), x.clone())
        };
        let result = run(c, operation as &Op, vec![left, right]).unwrap();
        if pair {
            let q = slot::get_item(c, &result, &Value::int(0)).unwrap();
            let r = slot::get_item(c, &result, &Value::int(1)).unwrap();
            assert_eq!(value(c, &q), Dom::QQ.from_int(2));
            assert_eq!(value(c, &r), Dom::QQ.from_int(0));
        } else {
            assert_eq!(
                value(c, &result),
                Dom::QQ.from_int(if remainder { 0 } else { 2 })
            );
        }
    }
}
#[test]
fn source_division_slots_all_directions_and_tuple_results() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "division_slot_source_x");
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let twice = crate::raw_ops::binary(&c, Arith::Add, &x, &x).unwrap();
    let two = attr::call(&c, &parent, "ground_new", vec![Value::int(2)]).unwrap();
    check(&c, x, twice, two);
}
#[test]
fn intrinsic_division_slots_do_not_project_named_parent_metadata() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("division_slot_intrinsic_x")], Dom::QQ);
    let x = SPoly::generator(&parent, 0);
    let twice = x.add(&x);
    let domain = Dom::Poly(parent);
    check(
        &c,
        Value::element(&domain, Coef::Poly(Arc::new(x))),
        Value::element(&domain, Coef::Poly(Arc::new(twice))),
        Value::element(&domain, domain.from_int(2)),
    );
}

#[test]
fn intrinsic_wide_forward_division_keeps_sparse_big_exponents() {
    use num_bigint::BigInt;
    use bela_polys::rings::big::BigPoly;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("division_slot_wide_x")], Dom::QQ);
    let poly = BigPoly::from_terms(
        &parent,
        vec![(vec![BigInt::from(1) << 100usize], Dom::QQ.from_int(1))],
    );
    let poly = Value::element(&Dom::Poly(parent), Coef::BigPoly(Arc::new(poly)));
    for operation in [&EXACT, &QUOTIENT, &REMAINDER, &PAIR] {
        let result = run(&c, operation, vec![poly.clone(), poly.clone()]).unwrap();
        let (result, expected) = if std::ptr::eq(operation, &PAIR) {
            (slot::get_item(&c, &result, &Value::int(0)).unwrap(), 1)
        } else {
            (
                result,
                if std::ptr::eq(operation, &REMAINDER) {
                    0
                } else {
                    1
                },
            )
        };
        assert_eq!(value(&c, &result), Dom::QQ.from_int(expected));
    }
}

#[test]
fn source_slots_keep_wide_exponents_on_both_sides_of_division() {
    use num_bigint::BigInt;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "division_slot_source_wide_x");
    let f = attr::get(&c, &parent, "zero").unwrap();
    let key = Value::Tuple(vec![Value::Int((BigInt::from(1) << 100usize).into())]);
    slot::set_item(&c, &f, key, Value::int(1)).unwrap();
    for operation in [&EXACT, &QUOTIENT, &REMAINDER, &PAIR] {
        let result = run(&c, operation, vec![f.clone(), f.clone()]).unwrap();
        let (result, expected) = if std::ptr::eq(operation, &PAIR) {
            (slot::get_item(&c, &result, &Value::int(0)).unwrap(), 1)
        } else {
            (
                result,
                if std::ptr::eq(operation, &REMAINDER) {
                    0
                } else {
                    1
                },
            )
        };
        assert_eq!(value(&c, &result), Dom::QQ.from_int(expected));
    }
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let q = run(&c, &QUOTIENT, vec![x.clone(), f.clone()]).unwrap();
    let r = run(&c, &REMAINDER, vec![x, f]).unwrap();
    assert_eq!(value(&c, &q), Dom::QQ.from_int(0));
    assert_eq!(value(&c, &r), Dom::QQ.from_int(3));
}
