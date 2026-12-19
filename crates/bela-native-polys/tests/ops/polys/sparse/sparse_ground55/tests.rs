use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{instance, slot};
use crate::{NativeHost, bind};
use std::sync::Arc;
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    domain::{Coef, Dom},
    rings::{PolyRing, SPoly},
};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

fn call(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Value {
    op.run(c, &bind(op, args, Vec::<(String, Value)>::new()).unwrap())
        .unwrap()
}
fn polynomial(c: &Ctx<'_>, terms: &[(usize, i64)]) -> Value {
    let ring = PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::ZZ);
    let p = SPoly::from_terms(
        &ring,
        terms
            .iter()
            .map(|(e, v)| (vec![*e], Coef::Int((*v).into()))),
    );
    Value::element(&Dom::Poly(ring), Coef::Poly(Arc::new(p)))
}
fn assert_polynomial(c: &Ctx<'_>, value: &Value, terms: &[(usize, i64)]) {
    assert!(instance::of(value).is_some());
    let (_, Coef::Poly(p)) = super::super::sparse_element_general14::snapshot(c, value)
        .unwrap()
        .unwrap()
    else {
        panic!("ordinary polynomial output")
    };
    assert_eq!(
        p.terms,
        terms
            .iter()
            .map(|(e, v)| (vec![*e], Coef::Int((*v).into())))
            .collect()
    );
}

#[test]
fn scalar_wrappers_construct_general_polynomials_without_a_runtime() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let f = polynomial(&c, &[(2, 6), (0, 4)]);
    assert_polynomial(
        &c,
        &call(&c, &POLYELEMENT_DUNDER_NEG, vec![f.clone()]),
        &[(2, -6), (0, -4)],
    );
    assert_polynomial(
        &c,
        &call(&c, &POLYELEMENT_MUL_GROUND, vec![f.clone(), Value::int(3)]),
        &[(2, 18), (0, 12)],
    );
    assert_polynomial(
        &c,
        &call(&c, &POLYELEMENT_QUO_GROUND, vec![f.clone(), Value::int(2)]),
        &[(2, 3), (0, 2)],
    );
    assert_polynomial(
        &c,
        &call(&c, &POLYELEMENT_MONIC, vec![f.clone()]),
        &[(2, 1)],
    );
    let primitive = call(&c, &POLYELEMENT_PRIMITIVE, vec![f.clone()]);
    let p = slot::get_item(&c, &primitive, &Value::int(1)).unwrap();
    assert_polynomial(&c, &p, &[(2, 3), (0, 2)]);
    let extracted = call(&c, &POLYELEMENT_EXTRACT_GROUND, vec![f.clone(), f]);
    for index in [1, 2] {
        assert_polynomial(
            &c,
            &slot::get_item(&c, &extracted, &Value::int(index)).unwrap(),
            &[(2, 3), (0, 2)],
        );
    }
}

#[test]
fn identity_shortcuts_preserve_native_general_owners() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let zero = owner(&c, polynomial(&c, &[])).unwrap();
    let f = owner(&c, polynomial(&c, &[(2, 6), (0, 4)])).unwrap();
    for (op, args, expected) in [
        (&POLYELEMENT_MONIC, vec![zero.clone()], &zero),
        (
            &POLYELEMENT_QUO_GROUND,
            vec![zero.clone(), Value::int(2)],
            &zero,
        ),
        (&POLYELEMENT_QUO_GROUND, vec![f.clone(), Value::int(1)], &f),
    ] {
        assert!(c.host.same_object(&call(&c, op, args), expected));
    }
}
