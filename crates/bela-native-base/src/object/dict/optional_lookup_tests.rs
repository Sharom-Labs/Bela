use super::*;

#[test]
fn absence_is_distinct_from_stored_none() {
    let core = bela_core::Context::new();
    let ctx = Ctx::new(&core, &crate::NativeHost);
    let state = new(Flavor::Dict);
    let key = Value::str("present");
    set_item(&ctx, &state, key.clone(), Value::None).unwrap();
    assert!(matches!(
        get_optional(&ctx, &state, &key).unwrap(),
        Some(Value::None)
    ));
    assert!(
        get_optional(&ctx, &state, &Value::str("missing"))
            .unwrap()
            .is_none()
    );
}
