use super::*;
use crate::{
    NativeHost,
    object::{attr, dict},
};
use bela_core::Context;
static PROPERTY: Property = Property {
    name: "field",
    get: |c, v| dict::get_item(c, &dict::of(v).expect("dictionary"), &Value::str("field")),
    set: Some(|c, v, value| {
        dict::set_item(
            c,
            &dict::of(v).expect("dictionary"),
            Value::str("field"),
            value,
        )
    }),
};
#[test]
fn property_accessors_keep_the_declared_kernels_and_release_locks() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let value = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let descriptor = descriptor(&PROPERTY);
    let get = attr::get(&c, &descriptor, "fget").unwrap();
    let set = attr::get(&c, &descriptor, "fset").unwrap();
    assert!(
        c.host
            .same_object(&descriptor, &super::descriptor(&PROPERTY))
    );
    assert!(
        c.host
            .same_object(&get, &attr::get(&c, &descriptor, "fget").unwrap())
    );
    assert!(c.host.is_callable(&get));
    super::call(&c, &set, &[value.clone(), Value::int(7)], &[])
        .unwrap()
        .unwrap();
    let result = super::call(&c, &get, &[value], &[]).unwrap().unwrap();
    assert!(matches!(result, Value::Int(n) if n.to_i64() == Some(7)));
}
