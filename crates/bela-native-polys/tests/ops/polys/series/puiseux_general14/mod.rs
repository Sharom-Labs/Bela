//! Source-record codecs shared by the Base and CoreOps Puiseux consumers.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, instance, slot};
use crate::{Ctx, NativeHost, Value};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;

#[test]
fn base_puiseux_consumers_decode_the_actual_source_records() {
    use crate::ops::polys::{puiseux, puiseux_general14};
    use bela_native_polys::ops::slim_po3_puiseux_state::RING_CLASS;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = base::construct(
        &c,
        &Value::ClassIdentity(RING_CLASS.identity()),
        vec![Value::str("x"), Value::Domain(Dom::QQ)],
        vec![],
    )
    .unwrap();
    assert!(instance::of(&parent).is_some());
    let generator =
        slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    assert!(instance::of(&generator).is_some());
    assert!(puiseux_general14::ring(&c, &parent).unwrap().is_some());
    let invoke = |op: &'static crate::Op| {
        op.run(
            &c,
            &crate::bind(op, vec![generator.clone()], Vec::<(String, Value)>::new()).unwrap(),
        )
        .unwrap()
    };
    let derivative = puiseux::DIFF
        .run(
            &c,
            &crate::bind(
                &puiseux::DIFF,
                vec![generator.clone(), generator.clone()],
                Vec::<(String, Value)>::new(),
            )
            .unwrap(),
        )
        .unwrap();
    assert!(instance::of(&derivative).is_some());
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &derivative, "ring").unwrap())
    );
    let derivative_poly = attr::get(&c, &derivative, "poly").unwrap();
    assert!(instance::of(&derivative_poly).is_some());
    let initial = invoke(&puiseux::AS_EXPR);
    attr::set(&c, &generator, "monom", Value::Tuple(vec![Value::int(1)])).unwrap();
    let current = invoke(&puiseux::AS_EXPR);
    assert!(matches!(current, Value::Expr(ref e) if e.is_one()));
    assert!(!matches!(initial, Value::Expr(ref e) if e.is_one()));
    assert!(
        puiseux_general14::value(&c, &generator)
            .unwrap()
            .unwrap()
            .p
            .is_one()
    );
    let terms = invoke(&puiseux::TO_DICT);
    assert_eq!(slot::len(&c, &terms).unwrap(), 1);
}

#[test]
fn intrinsic_puiseux_consumers_still_accept_private_kernel_values() {
    use crate::ops::polys::{puiseux_general14, ring_series::PuiseuxValue};
    use std::sync::Arc;
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = bela_polys::rings::PolyRing::new(vec![], Dom::QQ);
    let value = Value::Puiseux(Arc::new(PuiseuxValue {
        p: bela_polys::puiseux::PuiseuxPoly::ground(&ring, Dom::QQ.one()),
        source: None,
    }));
    assert!(
        puiseux_general14::value(&c, &value)
            .unwrap()
            .unwrap()
            .p
            .is_one()
    );
    let parent = Value::PuiseuxRing(ring.clone());
    assert!(Arc::ptr_eq(
        &ring,
        &puiseux_general14::ring(&c, &parent).unwrap().unwrap()
    ));
}

#[test]
fn puiseux_snapshot_publication_preserves_repeated_leaf_identity() {
    use crate::ops::polys::{puiseux_general14, ring_series::PuiseuxValue};
    use std::sync::Arc;
    use bela_native_polys::ops::slim_po3_puiseux_state::RING_CLASS;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = base::construct(
        &c,
        &Value::ClassIdentity(RING_CLASS.identity()),
        vec![Value::str("x"), Value::Domain(Dom::QQ)],
        vec![],
    )
    .unwrap();
    let ring = puiseux_general14::ring(&c, &parent).unwrap().unwrap();
    let kernel = Arc::new(PuiseuxValue {
        p: bela_polys::puiseux::PuiseuxPoly::generator(&ring, 0),
        source: Some(parent.clone()),
    });
    let result = crate::elements::publication::result(
        &c,
        Value::Tuple(vec![Value::Puiseux(kernel.clone()), Value::Puiseux(kernel)]),
    )
    .unwrap();
    let first = slot::get_item(&c, &result, &Value::int(0)).unwrap();
    let second = slot::get_item(&c, &result, &Value::int(1)).unwrap();
    assert!(instance::of(&first).is_some());
    assert!(c.host.same_object(&first, &second));
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &first, "ring").unwrap())
    );
}
