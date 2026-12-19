//! Shared composition preserves simultaneous replacements and source parents.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, slot};
use crate::{Arith, Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Context;
use bela_polys::{
    domain::{Coef, Dom},
    rings::{Gen, PolyRing, SPoly},
};
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Value {
    crate::raw_ops::binary(c, op, a, b).unwrap()
}
fn evaluate(c: &Ctx<'_>, value: &Value) -> Coef {
    let Some((_, Coef::Poly(poly))) = crate::elements::element_of(c, value).unwrap() else {
        panic!("polynomial")
    };
    poly.evaluate_in(0, &Dom::QQ.from_int(2))
        .evaluate_univariate(&Dom::QQ.from_int(3))
}
#[test]
fn source_composition_uses_simultaneous_sorted_and_duplicate_replacements() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "compose_source_x,compose_source_y");
    let gens = attr::get(&c, &parent, "gens").unwrap();
    let x = slot::get_item(&c, &gens, &Value::int(0)).unwrap();
    let y = slot::get_item(&c, &gens, &Value::int(1)).unwrap();
    let f = binary(
        &c,
        Arith::Add,
        &x,
        &binary(&c, Arith::Mul, &y, &Value::int(2)),
    );
    let result = run(
        &c,
        &crate::ops::slim_po3_compose::COMPOSE,
        vec![f.clone(), x.clone(), y.clone()],
    )
    .unwrap();
    assert_eq!(evaluate(&c, &result), Dom::QQ.from_int(9));
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &result, "ring").unwrap())
    );
    for replacements in [
        Value::List(vec![
            Value::Tuple(vec![x.clone(), y.clone()]),
            Value::Tuple(vec![y.clone(), x.clone()]),
        ]),
        Value::Dict(vec![(y.clone(), x.clone()), (x.clone(), y.clone())]),
    ] {
        let result = run(
            &c,
            &crate::ops::slim_po3_compose::COMPOSE,
            vec![f.clone(), replacements],
        )
        .unwrap();
        assert_eq!(evaluate(&c, &result), Dom::QQ.from_int(7));
    }
    let replacements = Value::List(vec![
        Value::Tuple(vec![x.clone(), y]),
        Value::Tuple(vec![x, Value::int(1)]),
    ]);
    let result = run(
        &c,
        &crate::ops::slim_po3_compose::COMPOSE,
        vec![f, replacements],
    )
    .unwrap();
    assert_eq!(evaluate(&c, &result), Dom::QQ.from_int(9));
}
#[test]
fn intrinsic_composition_keeps_named_generators_and_scalar_conversion() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("compose_intrinsic_x")], Dom::QQ);
    let x = SPoly::generator(&parent, 0);
    let f = x.add(&SPoly::one(&parent));
    let domain = Dom::Poly(parent);
    let x = Value::element(&domain, Coef::Poly(Arc::new(x)));
    let f = Value::element(&domain, Coef::Poly(Arc::new(f)));
    let result = run(
        &c,
        &crate::ops::slim_po3_compose::COMPOSE,
        vec![f, x, Value::int(2)],
    )
    .unwrap();
    let Some((_, Coef::Poly(poly))) = crate::elements::element_of(&c, &result).unwrap() else {
        panic!("polynomial")
    };
    assert_eq!(
        poly.evaluate_univariate(&Dom::QQ.from_int(3)),
        Dom::QQ.from_int(3)
    );
}
