//! A `dict` subclass natively: `SubsSet`'s items in its builtin part, its
//! `rewrites` in its `__dict__`, inherited builtin slots and methods.
use crate::object::{attr, class, copy, repr, slot};
use crate::{Ctx, Value};

use super::tests::ctx;

fn subsset(c: &Ctx<'_>) -> Value {
    let spec = class::spec("sympy.series.gruntz.SubsSet").unwrap();
    crate::class_identity::Identity::construct(&spec.identity(), c, &[], &[]).unwrap()
}

#[test]
fn a_native_dict_subclass() {
    let c = ctx();
    let s = subsset(&c);
    let x = bela_core::Context::global().symbol("x");
    let key = Value::Expr(x.clone());
    // `s[x]` makes a Dummy once (the class `__getitem__`).
    let d = slot::get_item(&c, &s, &key).unwrap();
    let again = slot::get_item(&c, &s, &key).unwrap();
    assert_eq!(d.to_expr(), again.to_expr());
    assert_eq!(slot::len(&c, &s).unwrap(), 1);
    assert!(slot::contains(&c, &s, &key).unwrap());
    // Inherited builtin methods; the class `__repr__` with `super()`.
    let keys = attr::call(&c, &s, "keys", vec![]).unwrap();
    assert_eq!(repr::of(&c, &keys).unwrap(), "dict_keys([x])");
    let text = repr::of(&c, &s).unwrap();
    assert!(
        text.starts_with("{x: _Dummy_") && text.ends_with("}, {}"),
        "{text}"
    );
    // `do_subs` and `copy` (a new SubsSet with a copy of `rewrites`).
    let e = Value::Expr(
        bela_core::Context::global()
            .add(vec![d.to_expr().unwrap(), x.clone()])
            .unwrap(),
    );
    let done = attr::call(&c, &s, "do_subs", vec![e]).unwrap();
    assert_eq!(done.py_repr().unwrap(), "2*x");
    let cp = attr::call(&c, &s, "copy", vec![]).unwrap();
    assert_eq!(slot::len(&c, &cp).unwrap(), 1);
    let (Value::Shared(a), Value::Shared(b)) = (
        attr::get(&c, &s, "rewrites").unwrap(),
        attr::get(&c, &cp, "rewrites").unwrap(),
    ) else {
        panic!()
    };
    assert!(!a.is(&b));
    // `meets`, and `copy.copy` keeps the items and the attributes.
    let other = subsset(&c);
    assert_eq!(
        attr::call(&c, &s, "meets", vec![other.clone()])
            .unwrap()
            .py_repr()
            .unwrap(),
        "False"
    );
    slot::get_item(&c, &other, &key).unwrap();
    assert_eq!(
        attr::call(&c, &s, "meets", vec![other])
            .unwrap()
            .py_repr()
            .unwrap(),
        "True"
    );
    let shallow = copy::shallow(&c, &s).unwrap();
    assert_eq!(slot::len(&c, &shallow).unwrap(), 1);
}
