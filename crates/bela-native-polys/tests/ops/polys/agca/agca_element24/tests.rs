use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{NativeHost, object::slot};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{agca::Module, domain::Dom};
fn construct(c: &Ctx<'_>, class: &'static ClassSpec, parent: Value, data: Value) -> Value {
    base::construct(
        c,
        &Value::ClassIdentity(class.identity()),
        vec![parent, data],
        vec![],
    )
    .unwrap()
}
#[test]
fn mathematical_projection_reads_live_fields_without_becoming_state() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let parent = Value::AgcaModule(Module::free_plain(&Dom::ZZ, 2));
    let data =
        crate::object::copy::adopt_snapshot(&c, Value::List(vec![Value::int(2), Value::int(3)]))
            .unwrap();
    let element = construct(&c, &FREE_CLASS, parent.clone(), data.clone());
    assert!(
        c.host
            .same_object(&attr::get(&c, &element, "module").unwrap(), &parent)
    );
    assert!(
        c.host
            .same_object(&attr::get(&c, &element, "data").unwrap(), &data)
    );
    let before = snapshot(&c, &element).unwrap().unwrap();
    slot::set_item(&c, &data, Value::int(0), Value::int(0)).unwrap();
    let after = snapshot(&c, &element).unwrap().unwrap();
    assert!(!before.data[0].is_zero());
    assert!(after.data[0].is_zero());
    assert!(
        c.host
            .same_object(&attr::get(&c, &element, "data").unwrap(), &data)
    );
}
#[test]
fn raw_native_wrappers_use_generic_construction_and_scalar_slots() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let parent = Value::Shared(
        instance::new(
            &super::super::order_object15::BASE_CLASS,
            super::super::order_object15::BASE_CLASS.identity(),
        )
        .object(),
    );
    attr::set(&c, &parent, "ring", Value::Domain(Dom::ZZ)).unwrap();
    let left = construct(
        &c,
        &FREE_CLASS,
        parent.clone(),
        Value::Tuple(vec![Value::int(1), Value::int(2)]),
    );
    let right = construct(
        &c,
        &FREE_CLASS,
        parent.clone(),
        Value::Tuple(vec![Value::int(3)]),
    );
    let sum = attr::call(&c, &left, "__add__", vec![right]).unwrap();
    assert_eq!(
        attr::get(&c, &sum, "data").unwrap().py_repr().unwrap(),
        "(4,)"
    );
    let neg = crate::raw_ops::negate(&c, &left).unwrap();
    assert_eq!(
        attr::get(&c, &neg, "data").unwrap().py_repr().unwrap(),
        "(-1, -2)"
    );
    assert!(
        c.host
            .same_object(&attr::get(&c, &neg, "module").unwrap(), &parent)
    );
    let product = attr::call(&c, &left, "__mul__", vec![Value::int(3)]).unwrap();
    assert_eq!(
        attr::get(&c, &product, "data").unwrap().py_repr().unwrap(),
        "(3, 6)"
    );
}
