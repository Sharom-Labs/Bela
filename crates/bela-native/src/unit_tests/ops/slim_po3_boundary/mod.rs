//! Fresh mathematical transports cannot leak private adapter classes.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, instance, slot};
use crate::ops::slim_po3_boundary::source_result;
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Context;
use bela_polys::{
    domain::{Coef, Dom},
    rings::{PolyRing, SPoly},
};

fn ring(c: &Ctx<'_>, name: &str) -> Arc<PolyRing> {
    PolyRing::new(
        vec![bela_polytools::bridge::expr_gen(&c.core.symbol(name))],
        Dom::QQ,
    )
}
fn item(c: &Ctx<'_>, value: &Value, index: i64) -> Value {
    slot::get_item(c, value, &Value::int(index)).unwrap()
}
#[test]
fn fresh_polynomial_transports_preserve_parent_and_repeated_leaf_identity() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = ring(&c, "boundary_poly_x");
    let element = Value::element(
        &Dom::Poly(ring.clone()),
        Coef::Poly(Arc::new(SPoly::generator(&ring, 0))),
    );
    let result = source_result(
        &c,
        Value::Tuple(vec![
            element.clone(),
            element,
            crate::ops::polys::parents::value(ring, false),
        ]),
    )
    .unwrap();
    let first = item(&c, &result, 0);
    let second = item(&c, &result, 1);
    let parent = item(&c, &result, 2);
    assert!(instance::of(&first).is_some());
    assert!(instance::of(&parent).is_some());
    assert!(c.host.same_object(&first, &second));
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &first, "ring").unwrap())
    );
}
#[test]
fn fresh_fraction_transports_publish_source_numerators_and_denominators() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = ring(&c, "boundary_frac_x");
    let value = bela_polys::fields::SFrac::from_poly(SPoly::generator(&ring, 0)).unwrap();
    let element = Value::element(&Dom::Frac(ring.clone()), Coef::Frac(Arc::new(value)));
    let result = source_result(
        &c,
        Value::Tuple(vec![
            crate::ops::polys::parents::value(ring, true),
            element.clone(),
            element,
        ]),
    )
    .unwrap();
    let parent = item(&c, &result, 0);
    let element = item(&c, &result, 1);
    assert!(instance::of(&parent).is_some());
    assert!(instance::of(&element).is_some());
    assert!(c.host.same_object(&element, &item(&c, &result, 2)));
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &element, "field").unwrap())
    );
    let polynomial_parent = attr::get(&c, &parent, "ring").unwrap();
    for name in ["numer", "denom"] {
        let polynomial = attr::get(&c, &element, name).unwrap();
        assert!(instance::of(&polynomial).is_some());
        assert!(c.host.same_object(
            &polynomial_parent,
            &attr::get(&c, &polynomial, "ring").unwrap()
        ));
    }
}
#[test]
fn fresh_puiseux_transports_share_their_published_source_parent() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = ring(&c, "boundary_puiseux_x");
    let parent = Value::PuiseuxRing(ring.clone());
    let value = Value::Puiseux(Arc::new(crate::ops::polys::ring_series::PuiseuxValue {
        p: bela_polys::puiseux::PuiseuxPoly::generator(&ring, 0),
        source: Some(parent.clone()),
    }));
    let result = source_result(&c, Value::Tuple(vec![parent, value.clone(), value])).unwrap();
    let parent = item(&c, &result, 0);
    let first = item(&c, &result, 1);
    assert!(instance::of(&parent).is_some());
    assert!(instance::of(&first).is_some());
    assert!(c.host.same_object(&first, &item(&c, &result, 2)));
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &first, "ring").unwrap())
    );
}

#[test]
fn legacy_mutable_coefficient_transports_publish_with_the_existing_source_parent() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = super::ring(&c, "boundary_owned_x");
    let value = super::run(
        &c,
        &crate::ops::polys::parent_methods::R_GROUND_NEW,
        vec![parent.clone(), Value::int(1)],
    )
    .unwrap();
    assert!(
        matches!(&value, Value::Shared(object) if object.typed::<crate::ops::polys::element_state::Owner>().is_some())
    );
    let result = source_result(&c, Value::Tuple(vec![value.clone(), value])).unwrap();
    let first = item(&c, &result, 0);
    assert!(instance::of(&first).is_some());
    assert!(c.host.same_object(&first, &item(&c, &result, 1)));
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &first, "ring").unwrap())
    );
}

#[test]
fn canonical_ground_new_uses_the_source_program_and_retains_the_logical_ring() {
    let op = crate::OPS
        .iter()
        .find(|op| op.name == "PolyRing.ground_new")
        .unwrap();
    assert!(std::ptr::eq(
        *op,
        &crate::ops::polys::ring_general14::POLYRING_GROUND_NEW
    ));
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = super::ring(&c, "canonical_ground_x");
    let value = super::run(&c, op, vec![parent.clone(), Value::int(2)]).unwrap();
    assert!(instance::of(&value).is_some());
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &value, "ring").unwrap())
    );
}

#[test]
fn parent_transport_protocols_accept_source_records_and_fork_engine_fields() {
    use crate::ops::polys::parent_protocol as protocol;
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = super::ring(&c, "source_protocol_x");
    super::run(
        &c,
        &protocol::SET,
        vec![ring.clone(), Value::str("tag"), Value::int(23)],
    )
    .unwrap();
    let tag = super::run(&c, &protocol::GET, vec![ring.clone(), Value::str("tag")]).unwrap();
    assert!(crate::object::compare::equal(&c, &tag, &Value::int(23)).unwrap());
    let generator = item(&c, &attr::get(&c, &ring, "gens").unwrap(), 0);
    let parent = super::run(&c, &protocol::OF, vec![generator]).unwrap();
    assert!(c.host.same_object(&parent, &ring));
    let copy = super::run(&c, &protocol::FORK, vec![ring.clone()]).unwrap();
    assert!(!c.host.same_object(&copy, &ring));
    super::run(
        &c,
        &protocol::SET,
        vec![copy.clone(), Value::str("tag"), Value::int(24)],
    )
    .unwrap();
    let tag = super::run(&c, &protocol::GET, vec![ring.clone(), Value::str("tag")]).unwrap();
    assert!(crate::object::compare::equal(&c, &tag, &Value::int(23)).unwrap());
    let same = super::run(&c, &protocol::SAME, vec![ring, copy]).unwrap();
    assert!(!c.truthy(&same).unwrap());
}

#[test]
fn source_fraction_protocols_retain_children_and_share_coefficient_mutations() {
    use crate::ops::polys::{element_state as storage, fraction_methods as methods};
    let c = Ctx::new(Context::global(), &NativeHost);
    let field = super::run(
        &c,
        &crate::ops::slim_po3_family::FIELD_NEW,
        vec![
            Value::ClassIdentity(crate::ops::polys::field_general14::CLASS.identity()),
            Value::str("source_storage_x"),
            Value::Domain(Dom::QQ),
            Value::None,
        ],
    )
    .unwrap();
    let value = item(&c, &attr::get(&c, &field, "gens").unwrap(), 0);
    let numer = attr::get(&c, &value, "numer").unwrap();
    let denom = attr::get(&c, &value, "denom").unwrap();
    let child = super::run(
        &c,
        &storage::FRAC_GET,
        vec![value.clone(), Value::str("numer")],
    )
    .unwrap();
    assert!(c.host.same_object(&numer, &child));
    let positive = super::run(&c, &methods::POS, vec![value.clone()]).unwrap();
    assert!(
        c.host
            .same_object(&numer, &attr::get(&c, &positive, "numer").unwrap())
    );
    assert!(
        c.host
            .same_object(&denom, &attr::get(&c, &positive, "denom").unwrap())
    );
    let polynomial = super::run(&c, &methods::TO_POLY, vec![value]).unwrap();
    assert!(c.host.same_object(&numer, &polynomial));
    let key = Value::Tuple(vec![Value::int(0)]);
    super::run(
        &c,
        &storage::SET,
        vec![numer.clone(), key.clone(), Value::int(7)],
    )
    .unwrap();
    let coefficient = super::run(&c, &storage::GET, vec![polynomial, key]).unwrap();
    assert!(crate::object::compare::equal(&c, &coefficient, &Value::int(7)).unwrap());
}

#[test]
fn detached_argument_preparation_snapshots_before_source_mutation() {
    use crate::op::{Ty, pos};
    static PROBE: crate::Op = crate::Op::function(
        "detached_source_probe",
        "tests.detached_source_probe",
        &[pos("value", Ty::Any)],
        Ty::Any,
        |_, a| Ok(a.value(0)),
    )
    .detached();
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = super::ring(&c, "detached_snapshot_x");
    let source = item(&c, &attr::get(&c, &ring, "gens").unwrap(), 0);
    let arguments =
        crate::bind(&PROBE, vec![source.clone()], Vec::<(String, Value)>::new()).unwrap();
    let prepared = crate::ops::slim_po3_boundary::detached_arguments(&c, &arguments).unwrap();
    assert!(prepared.native_only());
    assert!(bela_native_polys::models::transport::elem(&prepared.value(0)).is_some());
    slot::set_item(
        &c,
        &source,
        Value::Tuple(vec![Value::int(0)]),
        Value::int(7),
    )
    .unwrap();
    let Some((Dom::Poly(_), Coef::Poly(poly))) =
        crate::elements::element_of(&c, &prepared.value(0)).unwrap()
    else {
        panic!("polynomial snapshot")
    };
    assert!(poly.terms.get(&vec![0]).is_none());
    assert!(slot::contains(&c, &source, &Value::Tuple(vec![Value::int(0)])).unwrap());
}
