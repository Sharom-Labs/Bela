//! N4 seam checks; included by the facade, which links the complete registry.
use std::sync::Arc;
use bela_native_tensor_support::{ARRAY, arrays};
use bela_tensor::array::snapshot::Class;

#[test]
fn array_payload_borrow_retains_the_original_allocation() {
    let core = bela_core::Context::global();
    let state = Arc::new(
        arrays::ArrayValue::from_cells(
            vec![1],
            vec![core.integer(7)],
            None,
            Class::ImmutableDense,
            false,
        )
        .unwrap(),
    );
    let value = ARRAY.value(state.clone());
    assert_eq!(Arc::strong_count(&state), 2);
    let borrowed = ARRAY.get(&value).unwrap();
    assert!(std::ptr::eq(borrowed, state.as_ref()));
    assert_eq!(Arc::strong_count(&state), 2);
    let retained = ARRAY.retain(&value).unwrap();
    assert!(Arc::ptr_eq(&state, &retained));
    assert_eq!(Arc::strong_count(&state), 3);
    assert_eq!(
        crate::object::value::mro(&value),
        vec![
            "ImmutableDenseNDimArray",
            "DenseNDimArray",
            "ImmutableNDimArray",
            "NDimArray",
            "Basic",
        ]
    );
    let crate::Value::Payload(payload) = value else {
        unreachable!()
    };
    assert_eq!((payload.descriptor().spec().protocols.c_kind)(&payload), 25);
}

#[test]
fn borrowed_mutation_is_visible_through_a_retained_payload_alias() {
    let core = bela_core::Context::global();
    let ctx = crate::Ctx::new(core, &crate::NativeHost);
    let value = ARRAY.value(Arc::new(
        arrays::ArrayValue::from_cells(
            vec![1],
            vec![core.integer(2)],
            None,
            Class::MutableDense,
            false,
        )
        .unwrap(),
    ));
    let alias = value.clone();
    arrays::mutable::assign(
        &ctx,
        ARRAY.get(&value).unwrap(),
        vec![0],
        vec![core.integer(9)],
    )
    .unwrap();
    assert_eq!(
        ARRAY.get(&alias).unwrap().cell(0, false).py_str().unwrap(),
        "9"
    );
    assert_eq!(
        Arc::as_ptr(&ARRAY.retain(&value).unwrap()),
        Arc::as_ptr(&ARRAY.retain(&alias).unwrap())
    );
}

#[test]
fn retained_runtime_sources_are_traced_and_never_declared_runtime_free() {
    let core = bela_core::Context::global();
    let mut array = arrays::ArrayValue::from_cells(
        vec![1],
        vec![core.integer(1)],
        None,
        Class::ImmutableDense,
        false,
    )
    .unwrap();
    array.source = Some(crate::Value::Foreign(Arc::new(())));
    array.raw.insert(0, crate::Value::None);
    let crate::Value::Payload(payload) = ARRAY.value(Arc::new(array)) else {
        unreachable!()
    };
    let spec = payload.descriptor().spec();
    assert!(!(spec.runtime_free)(&payload));
    let mut roots = 0;
    assert!((spec.trace_unique)(&payload, &mut |_| {
        roots += 1;
        true
    }));
    assert_eq!(roots, 2);
}
