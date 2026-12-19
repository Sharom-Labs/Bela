//! Retained canonical diffgeom parent identity.
use crate::Value;
use crate::context::native_eq;

#[test]
fn retained_basic_parent_equality_is_recursive() {
    use crate::object::{class, set};
    use crate::ops::diffgeom21_model as model;
    let c = crate::protocols::native_ctx();
    let construct = |spec: &'static class::ClassSpec, args| {
        c.host
            .call_object(&Value::ClassIdentity(spec.identity()), args)
            .unwrap()
    };
    let parent = || {
        construct(
            &model::MANIFOLD,
            vec![Value::str("parent_eq"), Value::int(2)],
        )
    };
    let left = construct(&model::PATCH, vec![Value::str("p"), parent()]);
    let right = construct(&model::PATCH, vec![Value::str("p"), parent()]);
    let different = construct(&model::PATCH, vec![Value::str("q"), parent()]);
    assert!(!c.host.same_object(&left, &right));
    assert!(native_eq(&left, &right));
    assert!(crate::object::key::equal(&left, &right));
    assert!(!native_eq(&left, &different));
    let owners = set::from_items(&c, set::Flavor::Set, vec![left, right, different]).unwrap();
    assert_eq!(set::len(&c, &owners).unwrap(), 2);
}
