//! Domain-backed allocation fixtures live with the composed native API.
use crate::object::{
    base::{Base, call_on_class},
    instance,
};
use crate::{Ctx, Value};

#[test]
fn dict_and_list_new_allocate_without_initializers() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    for (builtin, spec) in [
        ("dict", &crate::ops::polys::sdm_object10::CLASS),
        ("list", &crate::ops::polys::ddm_object10::CLASS),
    ] {
        let identity = spec.identity();
        let value = call_on_class(
            &c,
            Base::Named("builtins", builtin),
            "__new__",
            vec![Value::ClassIdentity(identity.clone()), Value::int(42)],
            vec![("ignored".into(), Value::None)],
        )
        .unwrap();
        let state = instance::of(&value).unwrap();
        assert!(std::sync::Arc::ptr_eq(
            &identity,
            &instance::class(&state).unwrap()
        ));
        let part = instance::base(&value).unwrap().unwrap();
        assert_eq!(crate::object::slot::len(&c, &part).unwrap(), 0);
        assert!(
            crate::object::dict::items(&c, &instance::dict(&state).unwrap())
                .unwrap()
                .is_empty()
        );
        let empty = call_on_class(
            &c,
            Base::Named("builtins", builtin),
            "__new__",
            vec![Value::Builtin(builtin)],
            vec![],
        )
        .unwrap();
        assert_eq!(crate::object::slot::len(&c, &empty).unwrap(), 0);
    }
}
#[test]
fn builtin_new_rejects_missing_non_type_and_wrong_subtypes() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    for (args, message) in [
        (vec![], "dict.__new__(): not enough arguments"),
        (
            vec![Value::int(3)],
            "dict.__new__(X): X is not a type object (int)",
        ),
        (
            vec![Value::Builtin("list")],
            "dict.__new__(list): list is not a subtype of dict",
        ),
    ] {
        let error = call_on_class(&c, Base::Named("builtins", "dict"), "__new__", args, vec![])
            .unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
}
