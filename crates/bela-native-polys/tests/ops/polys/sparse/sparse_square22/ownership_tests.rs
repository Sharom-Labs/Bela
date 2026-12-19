use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    NativeHost,
    object::{dict, instance},
};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn native_leaf_zero_copy_and_generated_power_retain_source_protocols() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let ring =
        bela_polys::rings::PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::QQ);
    let parent = Value::Ring(ring.clone(), false);
    let zero = owner(&c, attr::get(&c, &parent, "zero").unwrap()).unwrap();
    assert!(instance::of(&zero).is_some(), "zero is source instance");
    assert!(
        dict::of(&instance::base(&zero).unwrap().unwrap()).is_some(),
        "zero has real dictionary"
    );
    let copy = attr::call(&c, &zero, "copy", vec![]).unwrap();
    assert!(
        dict::of(&instance::base(&copy).unwrap().unwrap()).is_some(),
        "copy has real dictionary"
    );
    let shared_parent = super::super::parents::value(ring, false);
    let shared_zero = owner(&c, attr::get(&c, &shared_parent, "zero").unwrap()).unwrap();
    let actual_parent = attr::get(&c, &shared_zero, "ring").unwrap();
    let (Value::Shared(expected), Value::Shared(actual)) = (&shared_parent, actual_parent) else {
        panic!("source factory must retain the real shared parent");
    };
    assert_eq!(expected.identity(), actual.identity());
    crate::method_dispatch::invoke(
        &c,
        &super::super::parent_protocol::SET,
        shared_parent.clone(),
        vec![Value::str("caller_marker"), Value::int(37)],
    )
    .unwrap();
    assert!(crate::native_eq(
        &attr::get(&c, &shared_parent, "caller_marker").unwrap(),
        &Value::int(37)
    ));
    let power = attr::call(
        &c,
        &shared_parent,
        "monomial_pow",
        vec![Value::Tuple(vec![Value::int(1)]), Value::int(2)],
    )
    .unwrap();
    assert!(crate::native_eq(&power, &Value::Tuple(vec![Value::int(2)])));
    let get = attr::get(&c, &zero, "get").unwrap();
    let value = base::construct(
        &c,
        &get,
        vec![Value::Tuple(vec![Value::int(1)]), Value::int(0)],
        vec![],
    )
    .unwrap();
    assert!(crate::native_eq(&value, &Value::int(0)));
    let coefficient = Value::element(&Dom::QQ, Dom::QQ.from_int(2));
    slot::set_item(&c, &copy, Value::Tuple(vec![Value::int(1)]), coefficient).unwrap();
    let power = attr::call(&c, &copy, "__pow__", vec![Value::int(5)]).unwrap();
    assert!(instance::of(&power).is_some());
    slot::set_item(
        &c,
        &copy,
        Value::Tuple(vec![Value::int(0)]),
        Value::element(&Dom::QQ, Dom::QQ.one()),
    )
    .unwrap();
    let squared = attr::call(&c, &copy, "square", vec![]).unwrap();
    assert!(instance::of(&squared).is_some());
    crate::method_dispatch::invoke(
        &c,
        &super::super::parent_protocol::SET,
        shared_parent.clone(),
        vec![Value::str("domain_new"), Value::int(37)],
    )
    .unwrap();
    assert!(
        attr::call(&c, &shared_parent, "domain_new", vec![Value::int(1)]).is_err(),
        "a stored non-callable must shadow the registered default method"
    );
}
