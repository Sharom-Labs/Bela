//! The constructor protocol (contract A7.6), natively: `object.__new__`'s
//! argument check, inherited `dict.__init__`/`list.__init__`, and the
//! builtin `__init__`/`update`/`extend` descriptors. Expected values are
//! CPython 3.14's.
use crate::class_identity::Identity;
use crate::object::base::{self, Base};
use crate::object::{attr, class, dict, list, repr, slot};
use crate::{Ctx, Value};

use super::tests::ctx;

fn message(e: &crate::NativeError) -> String {
    crate::error_message(e)
}

fn is_type_error(e: &crate::NativeError) -> bool {
    matches!(e, crate::NativeError::Core(bela_core::Error::Type(_)))
}

fn construct(
    c: &Ctx<'_>,
    key: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> crate::Result<Value> {
    let spec = class::spec(key).unwrap();
    Identity::construct(&spec.identity(), c, &args, &kwargs)
}

fn ints(xs: &[i64]) -> Vec<Value> {
    xs.iter().map(|&x| Value::int(x)).collect()
}

const BOSONIC: &str = "sympy.physics.secondquant.BosonicBasis";
const DENSITY: &str = "sympy.stats.frv.FiniteDensity";

#[test]
fn object_new_rejects_arguments_without_an_init() {
    let c = ctx();
    assert!(construct(&c, BOSONIC, vec![], vec![]).is_ok());
    for (args, kwargs) in [
        (ints(&[1]), vec![]),
        (vec![], vec![("probe".to_string(), Value::int(1))]),
        (vec![Value::None], vec![("probe".to_string(), Value::None)]),
    ] {
        let e = construct(&c, BOSONIC, args, kwargs).unwrap_err();
        assert!(is_type_error(&e));
        assert_eq!(message(&e), "BosonicBasis() takes no arguments");
    }
    // A class with an `__init__` (inherited along the native MRO) or a
    // slotted class with its own initializer still takes its arguments.
    let r = construct(
        &c,
        "sympy.codegen.rewriting.ReplaceOptim",
        vec![Value::None, Value::None],
        vec![],
    )
    .unwrap();
    assert!(attr::get(&c, &r, "cost_function").unwrap().is_none());
    let d = construct(
        &c,
        "sympy.integrals.risch.DecrementLevel",
        ints(&[3]),
        vec![],
    )
    .unwrap();
    assert_eq!(attr::get(&c, &d, "DE").unwrap().py_repr().unwrap(), "3");
}

#[test]
fn a_dict_subclass_inherits_dict_init() {
    let c = ctx();
    // `FiniteDensity({7: 42})`: a mapping argument.
    let mapping = Value::Dict(vec![(Value::int(7), Value::int(42))]);
    let f = construct(&c, DENSITY, vec![mapping], vec![]).unwrap();
    assert_eq!(slot::len(&c, &f).unwrap(), 1);
    assert_eq!(repr::of(&c, &f).unwrap(), "{7: 42}");
    // An engine dict, then keywords after the positional mapping.
    let d = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &d, Value::int(1), Value::int(2)).unwrap();
    let f = construct(
        &c,
        DENSITY,
        vec![Value::Shared(d.object())],
        vec![("a".to_string(), Value::int(3))],
    )
    .unwrap();
    assert_eq!(repr::of(&c, &f).unwrap(), "{1: 2, 'a': 3}");
    // A sequence of pairs; a later duplicate key replaces the value.
    let pairs = Value::List(vec![
        Value::Tuple(ints(&[1, 2])),
        Value::List(ints(&[3, 4])),
        Value::Tuple(ints(&[1, 5])),
    ]);
    let f = construct(&c, DENSITY, vec![pairs], vec![]).unwrap();
    assert_eq!(repr::of(&c, &f).unwrap(), "{1: 5, 3: 4}");
    // Another FiniteDensity: copied by its items (`dict(self)` too).
    let g = construct(&c, DENSITY, vec![f.clone()], vec![]).unwrap();
    assert_eq!(repr::of(&c, &g).unwrap(), "{1: 5, 3: 4}");
    let plain = attr::get(&c, &g, "dict").unwrap();
    assert!(dict::of(&plain).is_some());
    assert_eq!(repr::of(&c, &plain).unwrap(), "{1: 5, 3: 4}");
    // `__call__`: the value, or 0 when absent.
    let five = attr::call(&c, &g, "__call__", ints(&[1])).unwrap();
    assert_eq!(five.py_repr().unwrap(), "5");
    let zero = attr::call(&c, &g, "__call__", ints(&[9])).unwrap();
    assert_eq!(zero.py_repr().unwrap(), "0");
}

#[test]
fn dict_init_errors_are_cpythons() {
    let c = ctx();
    let e = construct(&c, DENSITY, ints(&[1, 2]), vec![]).unwrap_err();
    assert_eq!(message(&e), "dict expected at most 1 argument, got 2");
    let e = construct(
        &c,
        DENSITY,
        vec![Value::List(vec![Value::Tuple(ints(&[1, 2, 3]))])],
        vec![],
    )
    .unwrap_err();
    assert!(matches!(
        e,
        crate::NativeError::Core(bela_core::Error::InvalidArgument(_))
    ));
    assert_eq!(
        message(&e),
        "dictionary update sequence element #0 has length 3; 2 is required"
    );
    // A partial merge stays (the failing element is the second).
    let f = construct(&c, DENSITY, vec![], vec![]).unwrap();
    let bad = Value::List(vec![Value::Tuple(ints(&[1, 2])), Value::Tuple(ints(&[3]))]);
    assert!(attr::call(&c, &f, "update", vec![bad]).is_err());
    assert_eq!(repr::of(&c, &f).unwrap(), "{1: 2}");
}

#[test]
fn builtin_descriptors_init_update_extend() {
    let c = ctx();
    let named = |class| Base::Named("builtins", class);
    // `list.__init__(a, (1,))` fills (and first clears) the list.
    let l = list::new(ints(&[9]));
    let lv = Value::Shared(l.object());
    let r = base::call_on_class(
        &c,
        named("list"),
        "__init__",
        vec![lv.clone(), Value::Tuple(ints(&[1, 2]))],
        vec![],
    )
    .unwrap();
    assert!(r.is_none());
    assert_eq!(repr::of(&c, &lv).unwrap(), "[1, 2]");
    let e = base::call_on_class(
        &c,
        named("list"),
        "__init__",
        vec![lv.clone(), Value::Tuple(vec![]), Value::Tuple(vec![])],
        vec![],
    )
    .unwrap_err();
    assert_eq!(message(&e), "list expected at most 1 argument, got 2");
    let e = base::call_on_class(
        &c,
        named("list"),
        "__init__",
        vec![lv.clone()],
        vec![("a".into(), Value::int(1))],
    )
    .unwrap_err();
    assert_eq!(message(&e), "list() takes no keyword arguments");
    let e = base::call_on_class(&c, named("list"), "__init__", vec![Value::int(5)], vec![])
        .unwrap_err();
    assert_eq!(
        message(&e),
        "descriptor '__init__' requires a 'list' object but received a 'int'"
    );
    let e = base::call_on_class(&c, named("dict"), "__init__", vec![], vec![]).unwrap_err();
    assert_eq!(
        message(&e),
        "descriptor '__init__' of 'dict' object needs an argument"
    );
    // `l.extend(l)` doubles the list; `list.extend()` arity.
    attr::call(&c, &lv, "extend", vec![lv.clone()]).unwrap();
    assert_eq!(repr::of(&c, &lv).unwrap(), "[1, 2, 1, 2]");
    let e = attr::call(&c, &lv, "extend", vec![]).unwrap_err();
    assert_eq!(
        message(&e),
        "list.extend() takes exactly one argument (0 given)"
    );
    // `dict.__init__(d, m, **kw)` and `dict.update` on an engine dict.
    let d = dict::new(dict::Flavor::Dict);
    let dv = Value::Shared(d.object());
    base::call_on_class(
        &c,
        named("dict"),
        "__init__",
        vec![
            dv.clone(),
            Value::Dict(vec![(Value::int(1), Value::int(2))]),
        ],
        vec![("k".into(), Value::int(3))],
    )
    .unwrap();
    assert_eq!(repr::of(&c, &dv).unwrap(), "{1: 2, 'k': 3}");
    attr::call(
        &c,
        &dv,
        "update",
        vec![Value::List(vec![Value::Tuple(ints(&[1, 7]))])],
    )
    .unwrap();
    assert_eq!(repr::of(&c, &dv).unwrap(), "{1: 7, 'k': 3}");
    let e = attr::call(&c, &dv, "update", ints(&[1, 2])).unwrap_err();
    assert_eq!(message(&e), "update expected at most 1 argument, got 2");
    let e =
        base::call_on_class(&c, named("dict"), "update", vec![Value::int(5)], vec![]).unwrap_err();
    assert_eq!(
        message(&e),
        "descriptor 'update' for 'dict' objects doesn't apply to a 'int' object"
    );
}

#[test]
fn object_new_and_init_descriptors() {
    let c = ctx();
    let object = Base::Named("builtins", "object");
    let cls = Value::ClassIdentity(class::spec(BOSONIC).unwrap().identity());
    let made = base::call_on_class(&c, object, "__new__", vec![cls.clone()], vec![]).unwrap();
    assert!(crate::object::instance::of(&made).is_some());
    let e =
        base::call_on_class(&c, object, "__new__", vec![cls, Value::int(1)], vec![]).unwrap_err();
    assert_eq!(message(&e), "BosonicBasis() takes no arguments");
    let e = base::call_on_class(&c, object, "__new__", vec![Value::int(5)], vec![]).unwrap_err();
    assert_eq!(
        message(&e),
        "object.__new__(X): X is not a type object (int)"
    );
    // A receiver that inherits `object.__init__` names its own class.
    let e =
        base::call_on_class(&c, object, "__init__", vec![made, Value::int(1)], vec![]).unwrap_err();
    assert_eq!(
        message(&e),
        "BosonicBasis.__init__() takes exactly one argument (the instance to initialize)"
    );
}

#[test]
fn super_runs_builtin_subclass_initializers() {
    let c = ctx();
    for (key, input, kwargs, expected) in [
        (
            "sympy.core.cache._cache",
            Value::Tuple(ints(&[1, 2])),
            vec![],
            "[1, 2]",
        ),
        (
            DENSITY,
            Value::Dict(vec![(Value::int(1), Value::int(2))]),
            vec![("extra".into(), Value::int(3))],
            "{1: 2, 'extra': 3}",
        ),
    ] {
        let object = construct(&c, key, vec![], vec![]).unwrap();
        let spec = class::spec(key).unwrap();
        let result = base::call_super(
            &c,
            &object,
            Base::Native(spec),
            "__init__",
            vec![input],
            kwargs,
        )
        .unwrap();
        assert!(result.is_none());
        assert_eq!(repr::of(&c, &object).unwrap(), expected);
        // Reinitialization clears a list, but updates rather than clears a dict.
        base::call_super(&c, &object, Base::Native(spec), "__init__", vec![], vec![]).unwrap();
        assert_eq!(
            repr::of(&c, &object).unwrap(),
            if key == DENSITY { expected } else { "[]" }
        );
        let error = base::call_super(
            &c,
            &object,
            Base::Native(spec),
            "__init__",
            ints(&[1, 2]),
            vec![],
        )
        .unwrap_err();
        assert!(is_type_error(&error));
    }
}

#[test]
fn native_container_truth_uses_live_storage() {
    let c = ctx();
    for key in [DENSITY, "sympy.core.cache._cache"] {
        let object = construct(&c, key, vec![], vec![]).unwrap();
        assert!(!c.truthy(&object).unwrap());
        let input = if key == DENSITY {
            Value::Dict(vec![(Value::int(1), Value::int(2))])
        } else {
            Value::List(ints(&[1]))
        };
        base::call_super(
            &c,
            &object,
            Base::Native(class::spec(key).unwrap()),
            "__init__",
            vec![input],
            vec![],
        )
        .unwrap();
        assert!(c.truthy(&object).unwrap());
    }
    let d = dict::new(dict::Flavor::Dict);
    let value = Value::Shared(d.object());
    assert!(!c.truthy(&value).unwrap());
    dict::set_item(&c, &d, Value::int(1), Value::None).unwrap();
    assert!(c.truthy(&value).unwrap());
}

#[test]
fn lazy_call_binds_classmethods_to_the_class() {
    static METHOD: crate::Op = crate::Op::method(
        "LazyBindingProbe.probe",
        "tests.LazyBindingProbe.probe",
        "LazyBindingProbe",
        &[crate::op::pos("cls", crate::op::Ty::Any)],
        crate::op::Ty::Any,
        |_, args| Ok(args.value(0)),
    )
    .classmethod();
    static SPEC: class::ClassSpec = class::ClassSpec {
        key: "tests.LazyBindingProbe",
        name: "LazyBindingProbe",
        module: "tests",
        properties: &[],
        methods: &[&METHOD],
    };
    let c = ctx();
    let object = Value::Shared(crate::object::instance::new(&SPEC, SPEC.identity()).object());
    let result = attr::call_lazy(&c, &object, "probe", || Ok(vec![])).unwrap();
    assert!(matches!(result, Value::ClassIdentity(_)));
}
