//! The recipe gates natively: bound methods as values, classmethod binding,
//! class attributes, `type(self)(...)` construction, live globals and
//! helpers (their native fallbacks; the runtime paths are the host's).
use crate::object::base;
use crate::object::{attr, callable, class, key};
use crate::{Ctx, Value};

use super::tests::ctx;

fn construct(c: &Ctx<'_>, key: &str, args: &[Value]) -> Value {
    let spec = class::spec(key).unwrap();
    crate::class_identity::Identity::construct(&spec.identity(), c, args, &[]).unwrap()
}

#[test]
fn bound_methods_are_values() {
    let c = ctx();
    let q = construct(
        &c,
        "sympy.algebras.quaternion.Quaternion",
        &[1, 2, 3, 4].map(Value::int),
    );
    let m = attr::get(&c, &q, "set_norm").unwrap();
    assert!(callable::of(&m).is_some());
    assert!(
        m.py_repr()
            .unwrap()
            .starts_with("<bound method Quaternion.set_norm of ")
    );
    // Called later, through the host's call (as a callback would be).
    c.host.call_object(&m, vec![Value::None]).unwrap();
    assert_eq!(
        attr::get(&c, &q, "_norm").unwrap().py_repr().unwrap(),
        "None"
    );
    // A classmethod binds the class.
    let cnf = construct(&c, "sympy.assumptions.cnf.CNF", &[]);
    let from_prop = attr::get(&c, &cnf, "from_prop").unwrap();
    let (receiver, _) = callable::of(&from_prop).unwrap();
    assert!(matches!(receiver, Value::ClassIdentity(_)));
}

#[test]
fn class_attributes_and_construction_through_the_class() {
    let c = ctx();
    let q = construct(
        &c,
        "sympy.algebras.quaternion.Quaternion",
        &[1, 2, 3, 4].map(Value::int),
    );
    assert_eq!(
        attr::get(&c, &q, "_op_priority")
            .unwrap()
            .py_repr()
            .unwrap(),
        "11.0"
    );
    let spec = class::spec("sympy.algebras.quaternion.Quaternion").unwrap();
    let b = base::Base::Native(spec);
    assert_eq!(
        base::class_get(&c, b, "is_commutative")
            .unwrap()
            .py_repr()
            .unwrap(),
        "False"
    );
    // Shared class state: a write on the class is seen through instances.
    base::class_set(&c, b, "_op_priority", Value::int(12)).unwrap();
    assert_eq!(
        attr::get(&c, &q, "_op_priority")
            .unwrap()
            .py_repr()
            .unwrap(),
        "12"
    );
    base::class_set(&c, b, "_op_priority", Value::Float(11.0)).unwrap();
    // `type(self)(*self.args)`.
    let cls = base::type_of(&c, &q).unwrap();
    let args = attr::get(&c, &q, "args").unwrap();
    let Value::Tuple(args) = args else { panic!() };
    let r = base::construct(&c, &cls, args, vec![]).unwrap();
    assert!(key::equal(&q, &r));
}

#[test]
fn live_globals_and_helpers_fall_back_natively() {
    let c = ctx();
    let v = base::call_global(
        &c,
        "sympy.series.gruntz",
        "Dummy",
        vec![],
        vec![],
        |_, _| Ok(Value::str("native")),
    )
    .unwrap();
    assert_eq!(v.py_repr().unwrap(), "'native'");
    let h = base::call_helper(
        &c,
        "sympy.ntheory.primetest",
        "isprime",
        vec![Value::int(7)],
        |_, a| Ok(a[0].clone()),
    )
    .unwrap();
    assert_eq!(h.py_repr().unwrap(), "7");
}

/// Object-E review §14 / object-F F11: the first class-dict entry wins and
/// a non-data descriptor (a classmethod) is shadowed by an instance entry,
/// for positional and keyword calls alike.
#[test]
fn descriptor_precedence_follows_cpython() {
    let c = ctx();
    let cnf = construct(&c, "sympy.assumptions.cnf.CNF", &[]);
    let q = construct(
        &c,
        "sympy.algebras.quaternion.Quaternion",
        &[1, 2, 3, 4].map(Value::int),
    );
    let override_ = attr::get(&c, &q, "set_norm").unwrap();
    attr::set(&c, &cnf, "from_prop", override_).unwrap();
    // The instance entry is called (Quaternion.set_norm on q), not the
    // classmethod.
    attr::call(&c, &cnf, "from_prop", vec![Value::int(-1)])
        .err()
        .unwrap();
    let r = attr::call_kw(
        &c,
        &cnf,
        "from_prop",
        vec![],
        vec![("norm".into(), Value::None)],
    );
    assert!(r.is_ok());
    assert!(matches!(
        class::first_entry(
            class::spec("sympy.assumptions.cnf.CNF").unwrap(),
            "from_prop"
        ),
        Some(class::Entry::Method(_))
    ));
}

#[test]
fn class_metadata_and_unbound_methods_are_attributes() {
    let c = ctx();
    let spec = class::spec("sympy.integrals.risch.DecrementLevel").unwrap();
    let cls = Value::ClassIdentity(spec.identity());
    assert_eq!(
        attr::get(&c, &cls, "__name__").unwrap().py_repr().unwrap(),
        "'DecrementLevel'"
    );
    assert_eq!(
        attr::get(&c, &cls, "__slots__").unwrap().py_repr().unwrap(),
        "('DE',)"
    );
    assert!(matches!(
        attr::get(&c, &cls, "__init__").unwrap(),
        Value::Builtin("DecrementLevel.__init__")
    ));
    let cnf = Value::ClassIdentity(class::spec("sympy.assumptions.cnf.CNF").unwrap().identity());
    let new = attr::get(&c, &cnf, "from_prop").unwrap();
    assert!(callable::of(&new).is_some());
}

#[test]
fn native_local_functions_bind_lexical_environments_and_defaults() {
    use crate::op::pos;
    use crate::{Op, Ty};
    static BODY: Op = Op::function(
        "_test_local",
        "sympy_bela._runtime.test_local",
        &[
            pos("captures", Ty::Any),
            pos("first", Ty::Any),
            pos("second", Ty::Any),
        ],
        Ty::Any,
        |_, a| Ok(Value::Tuple(vec![a.value(0), a.value(1), a.value(2)])),
    );
    let c = ctx();
    let f = callable::function(callable::Function {
        op: &BODY,
        captures: Value::Tuple(vec![Value::int(42)]),
        capture_names: &["environment"],
        defaults: vec![Value::int(9)],
        name: "local",
        qualname: "outer.<locals>.local",
        module: "test",
    });
    assert_eq!(
        c.host
            .call_object(&f, vec![Value::int(3)])
            .unwrap()
            .py_repr()
            .unwrap(),
        "((42,), 3, 9)"
    );
    assert_eq!(
        c.host
            .call_kw(
                &f,
                vec![],
                vec![
                    ("first".into(), Value::int(7)),
                    ("second".into(), Value::int(8))
                ]
            )
            .unwrap()
            .py_repr()
            .unwrap(),
        "((42,), 7, 8)"
    );
}
