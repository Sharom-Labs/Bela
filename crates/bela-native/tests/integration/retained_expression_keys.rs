//! Cross-owner retained keys: moved intact out of the neutral Base test target.
use bela_native::Value;
use bela_native::object::key::{equal, hash};
use bela_physics::prelude::*;

#[test]
fn retained_expression_keys_compare_across_contexts() {
    fn keys(core: &bela_core::Context) -> Vec<Value> {
        let name = core.symbol("cross_context_key");
        vec![
            Value::Expr(name.clone()),
            Value::Expr(core.unit_dimension(&name, None).unwrap()),
            Value::Expr(
                core.unit_quantity(false, &name, &name, [None; 4], false)
                    .unwrap(),
            ),
            Value::Tuple(vec![Value::Expr(name)]),
        ]
    }
    let left = bela_core::Context::new();
    let stored = keys(&left);
    let state = bela_native::object::dict::new(bela_native::object::dict::Flavor::Dict);
    {
        let c = bela_native::Ctx::new(&left, &bela_native::NativeHost);
        for (index, key) in stored.iter().enumerate() {
            bela_native::object::dict::set_item(&c, &state, key.clone(), Value::int(index as i64))
                .unwrap();
        }
    }
    drop(left);
    let right = bela_core::Context::new();
    let c = bela_native::Ctx::new(&right, &bela_native::NativeHost);
    for (index, (stored, fresh)) in stored.iter().zip(keys(&right)).enumerate() {
        assert_eq!(hash(stored).unwrap(), hash(&fresh).unwrap());
        assert!(equal(stored, &fresh));
        assert!(equal(&fresh, stored));
        let value = bela_native::object::dict::get_item(&c, &state, &fresh).unwrap();
        assert_eq!(value.py_repr().unwrap(), index.to_string());
    }
    assert!(!equal(
        &stored[0],
        &Value::Expr(right.symbol("different_key"))
    ));
}
