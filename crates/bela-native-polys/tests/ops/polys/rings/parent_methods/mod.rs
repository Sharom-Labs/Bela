//! Source parent producers must use canonical fields, not stale projections.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, instance, slot};
use crate::{Ctx, NativeHost, Op, Value};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> crate::Result<Value> {
    op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
}
#[test]
fn parent_switches_construct_source_instances_from_current_fields() {
    use crate::ops::polys::parent_methods::{F_TO_RING, R_TO_FIELD};
    let c = Ctx::new(Context::global(), &NativeHost);
    let original = base::construct(
        &c,
        &Value::ClassIdentity(crate::ops::polys::ring_general14::CLASS.identity()),
        vec![Value::str("old_parent_symbol"), Value::Domain(Dom::QQ)],
        vec![],
    )
    .unwrap();
    let symbol = c.core.symbol("new_parent_symbol");
    attr::set(
        &c,
        &original,
        "symbols",
        Value::Tuple(vec![Value::Expr(symbol.clone())]),
    )
    .unwrap();
    attr::set(&c, &original, "domain", Value::Domain(Dom::ZZ)).unwrap();
    let field = run(&c, &R_TO_FIELD, vec![original.clone()]).unwrap();
    assert!(instance::of(&field).is_some());
    assert_eq!(
        c.domain(&attr::get(&c, &field, "domain").unwrap()).unwrap(),
        Some(Dom::ZZ)
    );
    let actual_symbol = slot::get_item(
        &c,
        &attr::get(&c, &field, "symbols").unwrap(),
        &Value::int(0),
    )
    .unwrap();
    assert!(crate::native_eq(&actual_symbol, &Value::Expr(symbol)));
    let field_ring = attr::get(&c, &field, "ring").unwrap();
    assert!(!c.host.same_object(&original, &field_ring));
    attr::set(&c, &field, "domain", Value::Domain(Dom::QQ)).unwrap();
    let ring = run(&c, &F_TO_RING, vec![field]).unwrap();
    assert!(instance::of(&ring).is_some());
    assert_eq!(
        c.domain(&attr::get(&c, &ring, "domain").unwrap()).unwrap(),
        Some(Dom::QQ)
    );
    assert!(!c.host.same_object(&ring, &field_ring));
}

#[test]
fn symmetric_polynomial_producer_keeps_source_parent_and_record_shape() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = base::construct(
        &c,
        &Value::ClassIdentity(crate::ops::polys::ring_general14::CLASS.identity()),
        vec![
            Value::str("symmetric_parent_x,symmetric_parent_y"),
            Value::Domain(Dom::QQ),
        ],
        vec![],
    )
    .unwrap();
    for n in 0..=2 {
        let value = run(
            &c,
            &crate::ops::polys::parent_methods::R_SYMMETRIC_POLY,
            vec![parent.clone(), Value::int(n)],
        )
        .unwrap();
        assert!(instance::of(&value).is_some());
        assert!(
            c.host
                .same_object(&parent, &attr::get(&c, &value, "ring").unwrap())
        );
    }
}
