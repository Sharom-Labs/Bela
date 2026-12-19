use super::*;
use crate::object::{dict, list};

#[test]
fn defaultdict_reconstruction_uses_the_factory_position() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    for factory in [Value::None, Value::Builtin("int")] {
        let original = Value::Shared(dict::new_default(factory).object());
        for values in [vec![], vec![Value::str("ab")]] {
            let items = Value::Shared(list::new(values).object());
            let error = iterable(&c, &original, items).unwrap_err();
            assert!(
                matches!(error, crate::NativeError::Core(Error::Type(ref msg)) if msg == "first argument must be callable or None")
            );
        }
    }
}
