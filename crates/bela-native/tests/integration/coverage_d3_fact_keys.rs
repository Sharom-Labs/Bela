//! Full-registry NativeHost: ordered engine keys, mutable caching and invalidation.
use bela_core::{
    Context,
    predicate::{Pred, as_predicate},
};
use bela_native::object::{iter, list};
use bela_native::{Ctx, NativeHost, Result, Value};

fn run(c: &Ctx<'_>, name: &str, values: Vec<Value>) -> Result<Value> {
    let op = bela_native::find(name).expect("registered operation");
    op.run(
        c,
        &bela_native::bind(op, values, Vec::<(String, Value)>::new())?,
    )
}

#[test]
fn native_keys_follow_engine_namespace_order_in_distinct_contexts() -> Result<()> {
    for core in [Context::new(), Context::new()] {
        let c = Ctx::new(&core, &NativeHost);
        let result = run(&c, "get_known_facts_keys", vec![])?;
        let values = iter::items(&c, &result)?;
        let expected = Pred::ALL
            .iter()
            .copied()
            .filter(|p| !p.is_binary())
            .collect::<Vec<_>>();
        assert_eq!(values.len(), 50);
        for (value, pred) in values.iter().zip(expected) {
            let value = c.sympify_expr(value)?;
            assert_eq!(value, core.predicate(pred));
            assert!(as_predicate(&value).is_some());
            assert!(!pred.is_binary());
        }
    }
    Ok(())
}

#[test]
fn native_cached_list_preserves_mutations_and_clear_cache_invalidates() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let first = run(&c, "get_known_facts_keys", vec![])?;
    let state = list::of(&first).expect("mutable native list");
    list::append(&state, Value::str("mutation"))?;
    let second = run(&c, "get_known_facts_keys", vec![])?;
    let settings =
        bela_native::object::memo::Settings::environment().expect("valid cache settings");
    if !settings.enabled || settings.maxsize == Some(0) {
        assert!(!c.host.same_object(&first, &second));
        assert_eq!(iter::items(&c, &second)?.len(), 50);
        return Ok(());
    }
    assert!(c.host.same_object(&first, &second));
    assert_eq!(iter::items(&c, &second)?.len(), 51);
    run(&c, "clear_cache", vec![])?;
    let third = run(&c, "get_known_facts_keys", vec![])?;
    assert!(!c.host.same_object(&first, &third));
    assert_eq!(iter::items(&c, &third)?.len(), 50);
    Ok(())
}

#[test]
fn native_binding_rejects_extra_arguments() {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let error = run(&c, "get_known_facts_keys", vec![Value::None]).unwrap_err();
    assert_eq!(
        bela_native::error::exception_class(&error),
        Some("TypeError")
    );
    assert_eq!(
        bela_native::error::error_message(&error),
        "get_known_facts_keys() takes 0 positional arguments but 1 was given"
    );
}
