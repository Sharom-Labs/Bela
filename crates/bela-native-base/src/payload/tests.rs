use super::*;
use crate::{NativeHost, shared::Shared};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Leaf {
    context: Arc<bela_core::Context>,
    number: i64,
    projections: AtomicUsize,
    roots: Vec<Value>,
}
fn leaf(p: &Payload) -> &Leaf {
    LEAF.borrow(p)
        .or_else(|| OTHER.borrow(p))
        .or_else(|| SNAPSHOT.borrow(p))
        .unwrap()
}
static SLOTS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: |_| "NeutralLeaf",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 999,
    render: |p, _, _| Ok(leaf(p).number.to_string()),
    to_expr: |p, _| {
        leaf(p).projections.fetch_add(1, Ordering::SeqCst);
        Ok(None)
    },
    truth: Some(|p, _| Ok(leaf(p).number != 0)),
    hash: Some(|p, _| Ok(leaf(p).number)),
    compare: Some(|p, _, other, op| {
        if leaf(p).number < 0 {
            return Err(bela_core::Error::Runtime("owner comparison failed".into()).into());
        }
        Ok(LEAF.get(other).map_or(Attempt::Declined, |other| {
            let equal = leaf(p).number == other.number;
            Attempt::Handled(Value::Bool(if op == CompareOp::Ne {
                !equal
            } else {
                equal
            }))
        }))
    }),
    binary: None,
    unary: None,
    len: Some(|_, _| Ok(2)),
    item: None,
    iter: None,
    get_attr: Some(|p, _, name| match name {
        "number" => Ok(Attempt::Handled(Value::int(leaf(p).number))),
        "failed_attribute" => Err(bela_core::Error::Runtime("owner getter failed".into()).into()),
        _ => Ok(Attempt::Declined),
    }),
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};
const fn spec(key: &'static str) -> PayloadSpec {
    PayloadSpec {
        stream: None,
        legacy_type_name: |p| Some((p.descriptor().spec().protocols.type_name)(p)),
        legacy_mro: None,
        fallible_conversion: false,
        key,
        exposure: Exposure::Public,
        protocols: &SLOTS,
        legacy_render: |p, _| Ok(leaf(p).number.to_string()),
        debug: |p, f| std::fmt::Debug::fmt(&leaf(p).number, f),
        legacy_expr: |_| None,
        legacy_truth: None,
        context: |p, context| {
            if std::ptr::eq(leaf(p).context.as_ref(), context) {
                Ok(())
            } else {
                Err(bela_core::Error::InvalidArgument("owner context mismatch".into()).into())
            }
        },
        runtime_free: |p| leaf(p).roots.is_empty(),
        trace_unique: |p, visit| leaf(p).roots.iter().all(visit),
        clear_unique: None,
    }
}
static LEAF: PayloadType<Leaf> = PayloadType::new(spec("test.neutral.leaf"));
static OTHER: PayloadType<Leaf> = PayloadType::new(spec("test.neutral.other"));
static SNAPSHOT: PayloadType<Leaf> = PayloadType::new(PayloadSpec {
    stream: None,
    legacy_type_name: |p| Some((p.descriptor().spec().protocols.type_name)(p)),
    legacy_mro: None,
    fallible_conversion: false,
    exposure: Exposure::SnapshotOnly,
    ..spec("test.neutral.snapshot")
});
fn data(context: Arc<bela_core::Context>, number: i64, roots: Vec<Value>) -> Arc<Leaf> {
    Arc::new(Leaf {
        context,
        number,
        projections: AtomicUsize::new(0),
        roots,
    })
}
#[test]
fn public_adapters_detect_nested_internal_transports() {
    let internal = SNAPSHOT.value(data(Arc::new(bela_core::Context::new()), 3, vec![]));
    let nested = Value::Dict(vec![(Value::str("field"), Value::Tuple(vec![internal]))]);
    assert_eq!(
        snapshot_only(&nested).unwrap().spec().key,
        "test.neutral.snapshot"
    );
    assert!(snapshot_only(&Value::int(3)).is_none());
}

#[test]
fn tokens_borrow_without_retaining_and_keep_the_original_allocation() {
    let context = Arc::new(bela_core::Context::new());
    let data = data(context, 3, vec![]);
    let pointer = Arc::as_ptr(&data);
    let value = LEAF.value(data.clone());
    assert!(std::ptr::eq(LEAF.get(&value).unwrap(), pointer));
    assert_eq!(Arc::strong_count(&data), 2);
    assert!(OTHER.get(&value).is_none());
    assert!(OTHER.retain(&value).is_none());
    assert_eq!(Arc::strong_count(&data), 2);
    let retained = LEAF.retain(&value).unwrap();
    assert!(Arc::ptr_eq(&data, &retained));
    assert_eq!(Arc::strong_count(&data), 3);
    drop(value);
    assert_eq!(retained.number, 3);
}
#[test]
fn no_projection_decline_error_and_context_are_distinct() {
    let core = Arc::new(bela_core::Context::new());
    let data = data(core.clone(), 3, vec![]);
    let value = LEAF.value(data.clone());
    let Value::Payload(p) = &value else {
        unreachable!()
    };
    let c = Ctx::new(&core, &NativeHost);
    assert!(c.truthy(&value).unwrap());
    assert_eq!((SLOTS.render)(p, &c, Render::Repr).unwrap(), "3");
    assert_eq!(SLOTS.hash.unwrap()(p, &c).unwrap(), 3);
    assert_eq!(crate::object::slot::len(&c, &value).unwrap(), 2);
    assert_eq!(data.projections.load(Ordering::SeqCst), 0);
    assert!(matches!(
        compare(&c, &value, &Value::None, CompareOp::Eq)
            .unwrap()
            .unwrap(),
        Attempt::Declined
    ));
    assert!((SLOTS.to_expr)(p, &c).unwrap().is_none());
    assert_eq!(data.projections.load(Ordering::SeqCst), 1);
    let other = bela_core::Context::new();
    assert!(
        Ctx::new(&other, &NativeHost)
            .truthy(&value)
            .unwrap_err()
            .to_string()
            .contains("owner context mismatch")
    );
    let bad = LEAF.value(self::data(core.clone(), -1, vec![]));
    let Value::Payload(p) = &bad else {
        unreachable!()
    };
    assert_eq!(
        SLOTS.compare.unwrap()(p, &c, &Value::None, CompareOp::Eq)
            .unwrap_err()
            .to_string(),
        bela_core::Error::Runtime("owner comparison failed".into()).to_string()
    );
}
#[test]
fn memo_distinguishes_two_views_of_the_same_allocation() {
    let data = data(Arc::new(bela_core::Context::new()), 3, vec![]);
    let a = LEAF.value(data.clone());
    let b = OTHER.value(data);
    let mut memo = CopyMemo::default();
    memo.remember(&a, Value::int(1));
    assert!(memo.get(&a).is_some());
    assert!(memo.get(&b).is_none());
}
#[test]
fn runtime_roots_are_traced_only_under_unique_native_ownership() {
    let value = LEAF.value(data(
        Arc::new(bela_core::Context::new()),
        3,
        vec![Value::Foreign(Arc::new("runtime root"))],
    ));
    let Value::Payload(p) = &value else {
        unreachable!()
    };
    assert!(!(p.descriptor().spec().runtime_free)(p));
    let alias = value.clone();
    let mut count = 0;
    crate::object::generator::value_edges(&value, &mut |_| {
        count += 1;
        Ok::<_, ()>(())
    })
    .unwrap();
    assert_eq!(count, 0);
    drop(alias);
    crate::object::generator::value_edges(&value, &mut |_| {
        count += 1;
        Ok::<_, ()>(())
    })
    .unwrap();
    assert_eq!(count, 1);
    assert!(
        crate::object::generator::value_edges(&value, &mut |_| Err::<(), _>("visitor failed"))
            .is_err()
    );
}
#[test]
fn deep_copy_memo_preserves_a_shared_cycle_without_holding_a_lock() {
    let original = Shared::with_protocols("neutral copy node", &GRAPH, None::<Value>);
    let value = Value::Shared(original.object());
    *original.lock().unwrap() = Some(value.clone());
    let mut memo = CopyMemo::default();
    let core = bela_core::Context::new();
    let copied = super::copy(
        &Ctx::new(&core, &NativeHost),
        &value,
        CopyMode::Deep,
        &mut memo,
    )
    .unwrap();
    let Value::Shared(object) = &copied else {
        unreachable!()
    };
    assert!(!object.is(&original.object()));
    let node = object.typed::<Option<Value>>().unwrap();
    let Value::Shared(child) = node.lock().unwrap().clone().unwrap() else {
        unreachable!()
    };
    assert!(child.is(object));
    *original.lock().unwrap() = None;
    *node.lock().unwrap() = None;
}

#[test]
fn runtime_container_copy_and_owner_copy_share_the_same_memo() {
    let original = Shared::with_protocols("neutral copy node", &GRAPH, None::<Value>);
    let value = Value::Shared(original.object());
    *original.lock().unwrap() = Some(value.clone());
    let container = Value::Tuple(vec![value.clone(), value]);
    let core = bela_core::Context::new();
    let copied = crate::object::copy::deep(&Ctx::new(&core, &NativeHost), &container).unwrap();
    let Value::Tuple(items) = copied else {
        unreachable!()
    };
    let (Value::Shared(first), Value::Shared(second)) = (&items[0], &items[1]) else {
        unreachable!()
    };
    assert!(first.is(second));
    assert!(!first.is(&original.object()));
    let node = first.typed::<Option<Value>>().unwrap();
    let Value::Shared(child) = node.lock().unwrap().clone().unwrap() else {
        unreachable!()
    };
    assert!(child.is(first));
    *original.lock().unwrap() = None;
    *node.lock().unwrap() = None;
}

fn copy_graph(
    object: &SharedObject,
    c: &Ctx<'_>,
    mode: CopyMode,
    memo: &mut CopyMemo,
) -> Result<Value> {
    if mode == CopyMode::Shallow {
        return Ok(Value::Shared(object.clone()));
    }
    let original = object.typed::<Option<Value>>().unwrap();
    let child = original.lock().unwrap().clone();
    let new = Shared::with_protocols("neutral copy node", &GRAPH, None::<Value>);
    let result = Value::Shared(new.object());
    memo.remember(&Value::Shared(object.clone()), result.clone());
    let child = child
        .as_ref()
        .map(|value| super::copy(c, value, mode, memo))
        .transpose()?;
    *new.lock().unwrap() = child;
    Ok(result)
}
static GRAPH_SLOTS: ValueProtocols<SharedObject> = ValueProtocols {
    mro: None,
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: |_| "NeutralGraph",
    class: |_| None,
    identity: |o| Some(o.identity()),
    c_kind: |_| 185,
    render: |_, _, _| Ok("NeutralGraph".into()),
    to_expr: |_, _| Ok(None),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: copy_graph,
};
static GRAPH_FACTS: SharedFacts = SharedFacts {
    protocols: &GRAPH_SLOTS,
    context: |_, _| Ok(()),
    runtime_free: |_| false,
    trace_unique: |object, visit| {
        let state = object.typed::<Option<Value>>().unwrap();
        let Some(guard) = state.try_lock() else {
            return false;
        };
        guard.as_ref().is_none_or(visit)
    },
    clear_unique: Some(|object| {
        let state = object.typed::<Option<Value>>().unwrap();
        let released = match state.try_lock() {
            Some(mut guard) => guard.take(),
            None => return,
        };
        drop(state);
        drop(released);
    }),
};
static GRAPH: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "test.neutral.graph",
    full: Some(&GRAPH_FACTS),
    ..crate::protocols::Protocols::EMPTY
};

#[test]
fn shared_clear_respects_aliases_and_releases_before_a_runtime_finalizer() {
    struct RuntimeFinalizer {
        parent: crate::shared::WeakObject,
        observed: Arc<AtomicUsize>,
    }
    impl Drop for RuntimeFinalizer {
        fn drop(&mut self) {
            let parent = self.parent.upgrade().unwrap();
            let state = parent.typed::<Option<Value>>().unwrap();
            self.observed.store(
                if state.try_lock().is_some() { 1 } else { 2 },
                Ordering::SeqCst,
            );
        }
    }
    let state = Shared::with_protocols("neutral graph", &GRAPH, None::<Value>);
    let object = state.object();
    let observed = Arc::new(AtomicUsize::new(0));
    *state.lock().unwrap() = Some(Value::Foreign(Arc::new(RuntimeFinalizer {
        parent: object.downgrade(),
        observed: observed.clone(),
    })));
    drop(state);
    let value = Value::Shared(object);
    let alias = value.clone();
    crate::object::generator::clear_value_unique(&value);
    assert_eq!(observed.load(Ordering::SeqCst), 0);
    drop(alias);
    crate::object::generator::clear_value_unique(&value);
    assert_eq!(observed.load(Ordering::SeqCst), 1);
}

#[test]
fn owner_gc_callbacks_never_block_on_a_running_or_poisoned_owner() {
    let state = Shared::with_protocols("neutral graph", &GRAPH, None::<Value>);
    let object = state.object();
    let guard = state.lock().unwrap();
    assert!(!(GRAPH_FACTS.trace_unique)(&object, &mut |_| panic!(
        "busy owner must not visit"
    )));
    GRAPH_FACTS.clear_unique.unwrap()(&object);
    drop(guard);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = state.lock().unwrap();
        panic!("poison owner");
    }));
    assert!(!(GRAPH_FACTS.trace_unique)(&object, &mut |_| panic!(
        "poisoned owner must not visit"
    )));
    GRAPH_FACTS.clear_unique.unwrap()(&object);
}

#[test]
fn ordinary_attribute_access_uses_the_opaque_owner_protocol() {
    let context = Arc::new(bela_core::Context::new());
    let state = data(context.clone(), 17, vec![]);
    let value = LEAF.value(state.clone());
    let c = Ctx::new(&context, &NativeHost);
    assert!(crate::native_eq(
        &crate::object::attr::get(&c, &value, "number").unwrap(),
        &Value::int(17),
    ));
    let error = crate::object::attr::get(&c, &value, "failed_attribute").unwrap_err();
    assert!(
        matches!(error, crate::NativeError::Core(bela_core::Error::Runtime(message))
        if message == "owner getter failed")
    );
    assert_eq!(state.projections.load(Ordering::SeqCst), 0);
}

#[test]
fn equality_dispatch_uses_owner_slots_in_both_directions_and_nested_containers() {
    let core = Arc::new(bela_core::Context::new());
    let c = Ctx::new(&core, &NativeHost);
    let left = LEAF.value(data(core.clone(), 3, vec![]));
    let right = OTHER.value(data(core.clone(), 3, vec![]));
    // OTHER is not accepted as a right operand; its reflected slot accepts
    // LEAF. Neither value has a Source class or a mathematical projection.
    for (a, b) in [(&left, &right), (&right, &left)] {
        assert!(crate::object::compare::equal(&c, a, b).unwrap());
        assert!(
            c.truthy(&crate::object::compare::rich_equal(&c, a, b).unwrap())
                .unwrap()
        );
        assert!(
            !c.truthy(&crate::object::compare::rich_not_equal(&c, a, b).unwrap())
                .unwrap()
        );
        assert!(
            crate::object::compare::equal(
                &c,
                &Value::Tuple(vec![a.clone()]),
                &Value::Tuple(vec![b.clone()])
            )
            .unwrap()
        );
    }
    let unequal = LEAF.value(data(core.clone(), 4, vec![]));
    assert!(!crate::object::compare::equal(&c, &left, &unequal).unwrap());
    let failed = OTHER.value(data(core.clone(), -1, vec![]));
    let error = crate::object::compare::rich_equal(&c, &failed, &left).unwrap_err();
    assert_eq!(crate::error_message(&error), "owner comparison failed");
    assert!(!crate::object::compare::equal(&c, &left, &Value::None).unwrap());
}

#[test]
fn borrowed_arc_transport_keeps_the_original_allocation_and_reference_counts() {
    static TOKEN: ArcPayloadType<u64> = ArcPayloadType::new(spec("test.borrowed_arc"));
    static OTHER: ArcPayloadType<i64> = ArcPayloadType::new(spec("test.borrowed_arc"));
    let original = Arc::new(42);
    let value = TOKEN.value(original.clone());
    assert_eq!(Arc::strong_count(&original), 2);
    assert!(std::ptr::eq(
        TOKEN.data(&value).unwrap(),
        Arc::as_ptr(&original)
    ));
    let Value::Payload(payload) = &value else {
        unreachable!()
    };
    assert_eq!(payload.strong_count(), 2);
    assert!(OTHER.get(&value).is_none());
    {
        let borrowed = TOKEN.borrow(payload).unwrap();
        assert!(Arc::ptr_eq(&borrowed, &original));
        assert_eq!(Arc::strong_count(&original), 2);
        let retained = borrowed.clone();
        assert_eq!(Arc::strong_count(&original), 3);
        assert!(Arc::ptr_eq(&retained, &original));
        drop(retained);
    }
    assert_eq!(Arc::strong_count(&original), 2);
    let copy = value.clone();
    assert_eq!(Arc::strong_count(&original), 3);
    drop(copy);
    drop(value);
    assert_eq!(Arc::strong_count(&original), 1);
}

#[test]
fn borrowed_arc_descriptor_factory_preserves_allocation_and_weak_lifetime() {
    static TOKEN: ArcPayloadType<u64> = ArcPayloadType::new(spec("test.factory_arc"));
    let original = Arc::new(91_u64);
    let weak = Arc::downgrade(&original);
    let value = TOKEN.descriptor().from_arc(original.clone()).unwrap();
    assert!(TOKEN.descriptor().from_arc(Arc::new(91_i64)).is_none());
    {
        let view = TOKEN.get(&value).unwrap();
        assert!(Arc::ptr_eq(&view, &original));
        assert_eq!(Arc::strong_count(&original), 2);
    }
    let owned = TOKEN.into_arc(value).unwrap();
    assert!(Arc::ptr_eq(&owned, &original));
    drop(original);
    assert!(weak.upgrade().is_some());
    drop(owned);
    assert!(weak.upgrade().is_none());
}
