//! Slot layout (`Layout::Slots`) natively: `DecrementLevel`'s one slot, no
//! `__dict__`, CPython's messages, copies.
use crate::object::{attr, class, copy, instance, list};
use crate::{Ctx, Value};

use super::tests::ctx;

fn construct(c: &Ctx<'_>, de: Value) -> Value {
    let spec = class::spec("sympy.integrals.risch.DecrementLevel").unwrap();
    crate::class_identity::Identity::construct(&spec.identity(), c, &[de], &[]).unwrap()
}

fn error<T>(r: crate::Result<T>) -> String {
    crate::error_message(&r.err().unwrap())
}

#[test]
fn slots_without_a_dict() {
    let c = ctx();
    let de = Value::Shared(list::new(vec![Value::int(1)]).object());
    let d = construct(&c, de.clone());
    let same =
        |a: &Value, b: &Value| matches!((a, b), (Value::Shared(x), Value::Shared(y)) if x.is(y));
    assert!(same(&attr::get(&c, &d, "DE").unwrap(), &de));
    assert_eq!(
        error(attr::set(&c, &d, "x", Value::int(1))),
        "'DecrementLevel' object has no attribute 'x' and no __dict__ for setting new attributes"
    );
    assert_eq!(
        error(instance::dict(&instance::of(&d).unwrap())),
        "vars() argument must have __dict__ attribute"
    );
    attr::del(&c, &d, "DE").unwrap();
    assert_eq!(
        error(attr::get(&c, &d, "DE")),
        "'DecrementLevel' object has no attribute 'DE'"
    );
    assert_eq!(error(attr::del(&c, &d, "DE")), "DE");
    attr::set(&c, &d, "DE", de.clone()).unwrap();
    let shallow = copy::shallow(&c, &d).unwrap();
    assert!(same(&attr::get(&c, &shallow, "DE").unwrap(), &de));
    let deep = copy::deep(&c, &d).unwrap();
    let copied = attr::get(&c, &deep, "DE").unwrap();
    assert!(!same(&copied, &de));
    assert_eq!(
        copied.py_repr().unwrap_or_default(),
        de.py_repr().unwrap_or_default()
    );
}

#[test]
fn basic_backing_composes_with_real_slots_and_state_transfer() {
    let c = ctx();
    for (key, has_dict) in [
        ("sympy_bela._probes.BasicSlotsProbe", false),
        ("sympy_bela._probes.BasicSlotsDictProbe", true),
    ] {
        let spec = class::spec(key).unwrap();
        let value =
            crate::class_identity::Identity::construct(&spec.identity(), &c, &[Value::int(7)], &[])
                .unwrap();
        assert!(instance::basic(&value).is_some());
        assert_eq!(
            attr::get(&c, &value, "args").unwrap().py_repr().unwrap(),
            "(7,)"
        );
        assert_eq!(
            instance::dict(&instance::of(&value).unwrap()).is_ok(),
            has_dict
        );
        assert_eq!(
            attr::set(&c, &value, "extra", Value::int(1)).is_ok(),
            has_dict
        );
        assert!(attr::get(&c, &value, "cache").is_err());
        let cache = Value::Shared(list::new(vec![Value::int(2)]).object());
        attr::set(&c, &value, "cache", cache.clone()).unwrap();
        let restored = crate::object::state::from_state(
            &c,
            &crate::object::state::to_state(&c, &value).unwrap(),
        )
        .unwrap();
        assert!(instance::basic(&restored).is_some());
        assert_eq!(
            attr::get(&c, &restored, "args").unwrap().py_repr().unwrap(),
            "(7,)"
        );
        assert_eq!(
            attr::get(&c, &restored, "cache")
                .unwrap()
                .py_repr()
                .unwrap(),
            "[2]"
        );
        assert_eq!(
            instance::dict(&instance::of(&restored).unwrap()).is_ok(),
            has_dict
        );
        attr::del(&c, &restored, "cache").unwrap();
        assert!(attr::get(&c, &restored, "cache").is_err());
        assert!(
            crate::object::base::call_on_class(
                &c,
                crate::object::base::Base::Named("builtins", "object"),
                "__new__",
                vec![Value::ClassIdentity(spec.identity())],
                vec![],
            )
            .is_err()
        );
    }
}
