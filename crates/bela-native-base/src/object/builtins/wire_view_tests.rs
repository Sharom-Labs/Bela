use super::*;
#[test]
fn literal_dictionary_get_does_not_swallow_equality_key_errors() {
    struct KeyErrorHost;
    impl crate::Host for KeyErrorHost {
        fn eq(&self, _: &Value, _: &Value) -> Result<bool> {
            Err(crate::NativeError::Key {
                key: Value::str("sentinel"),
                message: "sentinel".into(),
            })
        }
    }
    let c = Ctx::new(bela_core::Context::global(), &KeyErrorHost);
    let wire = Value::Dict(vec![(Value::int(1), Value::None)]);
    assert!(
        matches!(call(&c, &wire, "get", &[Value::int(2)]), Err(crate::NativeError::Key { message, .. }) if message == "sentinel")
    );
}

#[test]
fn literal_dictionary_get_retains_values_and_missing_defaults() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let marker = Value::Shared(list::new(vec![]).object());
    let wire = Value::Dict(vec![(Value::int(3), marker.clone())]);
    for (key, default) in [(3, Value::None), (4, marker.clone())] {
        let result =
            super::super::attr::call_lazy(&c, &wire, "get", || Ok(vec![Value::int(key), default]))
                .unwrap();
        assert!(c.host.same_object(&result, &marker));
    }
    assert!(matches!(
        call(&c, &wire, "get", &[Value::int(4)]).unwrap(),
        Some(Value::None)
    ));
    assert!(call(&c, &wire, "get", &[]).is_err());
    assert!(call(&c, &wire, "get", &[Value::None, Value::None, Value::None]).is_err());
    assert!(call(&c, &wire, "get", &[Value::List(vec![])]).is_err());
}

#[test]
fn literal_dictionary_views_preserve_order_and_value_identity() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let marker = Value::Shared(list::new(vec![Value::int(9)]).object());
    let wire = Value::Dict(vec![
        (Value::int(3), marker.clone()),
        (Value::int(1), Value::None),
    ]);
    for name in ["keys", "values", "items"] {
        let view = call(&c, &wire, name, &[]).unwrap().unwrap();
        let (snapshot, _) = super::super::iter::view_of(&view).unwrap();
        let entries = dict::items(&c, &snapshot).unwrap();
        assert!(matches!(entries[0].0, Value::Int(ref n) if n == &3.into()));
        let (Value::Shared(actual), Value::Shared(expected)) = (&entries[0].1, &marker) else {
            panic!("shared list")
        };
        assert_eq!(actual.identity(), expected.identity());
        assert!(call(&c, &wire, name, &[Value::None]).is_err());
    }
}
