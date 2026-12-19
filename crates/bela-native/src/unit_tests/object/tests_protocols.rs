//! Object-J protocols natively: the copy protocol's reconstruction through
//! `__new__` (A7.4, G8) and numeric slots of native instances (A6.5).
//! Expected values are CPython 3.14's / SymPy 1.14's.
use crate::class_identity::Identity;
use crate::object::class::{self, ClassSpec};
use crate::object::{attr, copy, instance};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};

use super::tests::ctx;

#[test]
fn copying_a_literal_reconstructs_through_its_new() {
    // SymPy: copy.copy(Literal(x)) -> Literal.__new__() missing 'lit'.
    let c = ctx();
    let spec = class::spec("sympy.assumptions.cnf.Literal").unwrap();
    let x = Value::Expr(bela_core::Context::global().symbol("x"));
    let a = Identity::construct(&spec.identity(), &c, &[x], &[]).unwrap();
    for e in [copy::shallow(&c, &a), copy::deep(&c, &a)] {
        let e = e.unwrap_err();
        assert!(matches!(
            e,
            crate::NativeError::Core(bela_core::Error::Type(_))
        ));
        assert!(
            crate::error_message(&e).contains("missing 1 required positional argument: 'lit'"),
            "{}",
            crate::error_message(&e)
        );
    }
}

fn add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = a.value(1);
    if instance::of(&other).is_some() || matches!(other, Value::Int(_)) {
        let n = attr::get(c, &a.value(0), "n")?;
        return Ok(Value::Tuple(vec![Value::str("add"), n, other]));
    }
    Ok(Value::NotImplemented)
}
fn radd(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Tuple(vec![Value::str("radd"), a.value(1)]))
}
fn iadd(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Tuple(vec![Value::str("iadd"), a.value(1)]))
}
static ADD: Op = Op::method(
    "SlotProbe.__add__",
    "tests.SlotProbe.__add__",
    "SlotProbe",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    add,
)
.borrow_objects();
static RADD: Op = Op::method(
    "SlotProbe.__radd__",
    "tests.SlotProbe.__radd__",
    "SlotProbe",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    radd,
)
.borrow_objects();
static IADD: Op = Op::method(
    "SlotProbe.__iadd__",
    "tests.SlotProbe.__iadd__",
    "SlotProbe",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    iadd,
)
.borrow_objects();
static PROBE: ClassSpec = ClassSpec {
    key: "tests.SlotProbe",
    name: "SlotProbe",
    module: "tests",
    properties: &[],
    methods: &[&ADD, &RADD],
};
static INPLACE: ClassSpec = ClassSpec {
    key: "tests.InplaceProbe",
    name: "InplaceProbe",
    module: "tests",
    properties: &[],
    methods: &[&IADD],
};

#[test]
fn native_instances_have_numeric_slots() {
    let c = ctx();
    let a = Value::Shared(instance::new(&PROBE, PROBE.identity()).object());
    attr::set(&c, &a, "n", Value::int(5)).unwrap();
    let r = c
        .host
        .binary_operator("+", &a, &Value::int(1))
        .unwrap()
        .unwrap();
    assert_eq!(r.py_repr().unwrap(), "('add', 5, 1)");
    // `1.5 + a`: float has no `__add__` for it natively; `a.__radd__`.
    let r = c
        .host
        .binary_operator("+", &Value::Float(1.5), &a)
        .unwrap()
        .unwrap();
    assert_eq!(r.py_repr().unwrap(), "('radd', 1.5)");
    // `a + 'x'`: __add__ declines and str has no reflected slot here.
    let e = c
        .host
        .binary_operator("+", &a, &Value::str("x"))
        .unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "unsupported operand type(s) for +: 'SlotProbe' and 'str'"
    );
    let b = Value::Shared(instance::new(&INPLACE, INPLACE.identity()).object());
    let r = c
        .host
        .inplace_operator("+", &b, &Value::int(2))
        .unwrap()
        .unwrap();
    assert_eq!(r.py_repr().unwrap(), "('iadd', 2)");
    let e = c.host.binary_operator("-", &b, &Value::int(2)).unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "unsupported operand type(s) for -: 'InplaceProbe' and 'int'"
    );
    // Neither operand an instance: not handled here.
    assert!(
        c.host
            .binary_operator("+", &Value::int(1), &Value::int(2))
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_source_exception_class_keeps_its_arguments() {
    // SymPy: ODEMatchError('review solver cannot solve:\nequation').
    let c = ctx();
    let spec = class::spec("sympy.solvers.ode.single.SingleODESolver").unwrap();
    let bosonic = class::spec("sympy.physics.secondquant.BosonicBasis").unwrap();
    let problem = Identity::construct(&bosonic.identity(), &c, &[], &[]).unwrap();
    attr::set(&c, &problem, "eq", Value::str("equation")).unwrap();
    let s = Identity::construct(&spec.identity(), &c, &[problem], &[]).unwrap();
    attr::set(&c, &s, "_matched", Value::Bool(false)).unwrap();
    attr::set(&c, &s, "hint", Value::str("review")).unwrap();
    let e = attr::call(&c, &s, "get_general_solution", vec![]).unwrap_err();
    assert_eq!(crate::exception_class(&e), Some("ODEMatchError"));
    assert_eq!(
        crate::error_message(&e),
        "review solver cannot solve:\nequation"
    );
    let crate::NativeError::Raised { module, args, .. } = e else {
        panic!("a raised source exception");
    };
    assert_eq!(module, "sympy.solvers.ode.single");
    assert_eq!(args.len(), 1);
    // The class default `_matched = None` is a class attribute.
    let fresh = Identity::construct(&spec.identity(), &c, &[Value::None], &[]).unwrap();
    assert!(attr::get(&c, &fresh, "_matched").unwrap().is_none());
}

#[test]
fn builtin_diagnostics_are_cpythons() {
    use crate::object::list;
    let c = ctx();
    let l = Value::Shared(list::new(vec![Value::int(1)]).object());
    let message = |name: &str, args: Vec<Value>| {
        crate::error_message(&attr::call(&c, &l, name, args).unwrap_err())
    };
    assert_eq!(
        message("__getitem__", vec![Value::None]),
        "list indices must be integers or slices, not NoneType"
    );
    assert_eq!(
        message("pop", vec![Value::None]),
        "'NoneType' object cannot be interpreted as an integer"
    );
    assert_eq!(
        message("index", vec![Value::int(1), Value::None]),
        "slice indices must be integers or have an __index__ method"
    );
    assert_eq!(
        message("index", vec![Value::int(5)]),
        "list.index(x): x not in list"
    );
    assert_eq!(
        message("append", vec![]),
        "list.append() takes exactly one argument (0 given)"
    );
    assert_eq!(
        message("clear", vec![Value::int(1)]),
        "list.clear() takes no arguments (1 given)"
    );
    assert_eq!(
        message("__len__", vec![Value::int(1)]),
        "expected 0 arguments, got 1"
    );
    let d = Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
    let e = attr::call(&c, &d, "keys", vec![Value::int(1)]).unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "dict.keys() takes no arguments (1 given)"
    );
}

fn frozen_setattr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.host.to_str(&a.value(1))?;
    if name == "locked" {
        return Err(crate::NativeError::raised(
            c,
            "dataclasses",
            "FrozenInstanceError",
            vec![Value::str(&format!("cannot assign to field '{name}'"))],
        ));
    }
    // `object.__setattr__(self, name, value)`.
    crate::object::base::call_on_class(
        c,
        crate::object::base::Base::Named("builtins", "object"),
        "__setattr__",
        vec![a.value(0), a.value(1), a.value(2)],
        vec![],
    )
}
static FROZEN_SETATTR: Op = Op::method(
    "FrozenProbe.__setattr__",
    "tests.FrozenProbe.__setattr__",
    "FrozenProbe",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    frozen_setattr,
)
.borrow_objects();
static FROZEN: ClassSpec = ClassSpec {
    key: "tests.FrozenProbe",
    name: "FrozenProbe",
    module: "tests",
    properties: &[],
    methods: &[&FROZEN_SETATTR],
};

#[test]
fn a_class_setattr_is_the_types_slot() {
    let c = ctx();
    let f = Value::Shared(instance::new(&FROZEN, FROZEN.identity()).object());
    attr::set(&c, &f, "free", Value::int(1)).unwrap();
    assert_eq!(attr::get(&c, &f, "free").unwrap().py_repr().unwrap(), "1");
    let e = attr::set(&c, &f, "locked", Value::int(2)).unwrap_err();
    assert_eq!(crate::exception_class(&e), Some("FrozenInstanceError"));
    assert_eq!(crate::error_message(&e), "cannot assign to field 'locked'");
    assert!(attr::get(&c, &f, "locked").is_err());
}

static ABSTRACT: ClassSpec = ClassSpec {
    key: "tests.AbstractProbe",
    name: "Probe",
    module: "tests",
    properties: &[],
    methods: &[],
};

#[test]
fn an_abstract_class_cannot_be_instantiated() {
    // probe: `Probe.__abstractmethods__ = ('missing',); Probe()`
    // (`class::construct` and `object.__new__` both run this check).
    use crate::object::base::{self, Base};
    let c = ctx();
    let set = |v: Vec<Value>| {
        base::class_set(
            &c,
            Base::Native(&ABSTRACT),
            "__abstractmethods__",
            Value::Tuple(v),
        )
        .unwrap()
    };
    set(vec![Value::str("missing")]);
    let e = crate::object::init::check_abstract(&c, &ABSTRACT, "Probe").unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "Can't instantiate abstract class Probe without an implementation for abstract method 'missing'"
    );
    set(vec![Value::str("b"), Value::str("a")]);
    let e = crate::object::init::check_abstract(&c, &ABSTRACT, "Probe").unwrap_err();
    assert!(crate::error_message(&e).ends_with("abstract methods 'a', 'b'"));
    set(vec![]);
    assert!(crate::object::init::check_abstract(&c, &ABSTRACT, "Probe").is_ok());
}

#[test]
fn owned_list_slices_are_fresh_and_keep_child_aliases() {
    use crate::object::{list, slot};
    use std::sync::Arc;
    let c = ctx();
    let child = Value::Shared(list::new(vec![]).object());
    let values =
        Value::Shared(list::new(vec![child.clone(), Value::int(1), child.clone()]).object());
    let slice = |step| {
        Value::Slice(Arc::new(crate::slice::Slice {
            start: Value::None,
            stop: Value::None,
            step,
            original: None,
        }))
    };
    let result = slot::get_item(&c, &values, &slice(Value::int(2))).unwrap();
    assert!(!c.host.same_object(&result, &values));
    let items = list::items(&list::of(&result).unwrap()).unwrap();
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|v| c.host.same_object(v, &child)));
    let reverse = slot::get_item(&c, &values, &slice(Value::int(-1))).unwrap();
    assert_eq!(list::len(&list::of(&reverse).unwrap()).unwrap(), 3);
    assert_eq!(
        crate::error_message(&slot::get_item(&c, &values, &slice(Value::int(0))).unwrap_err()),
        "slice step cannot be zero"
    );
}
