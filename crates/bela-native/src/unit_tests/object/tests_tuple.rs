//! Object-L: `tuple` subclasses and namedtuple-backed classes (contract
//! A7.3c, G17). Proof class `LoadBase`; expected values are live SymPy's
//! (`LoadBase(1, 2)` etc.).
use crate::Value;
use crate::object::{attr, base, class, copy, key, repr, slot};

use super::tests::ctx;

fn show(v: Value) -> String {
    repr::of(&ctx(), &v).unwrap()
}

fn construct(key: &str, args: Vec<Value>, kwargs: Vec<(String, Value)>) -> crate::Result<Value> {
    let c = ctx();
    let spec = class::spec(key).unwrap();
    base::construct(&c, &Value::ClassIdentity(spec.identity()), args, kwargs)
}

const LOAD: &str = "sympy.physics.mechanics.loads.LoadBase";

fn load(a: i64, b: i64) -> Value {
    construct(LOAD, vec![Value::int(a), Value::int(b)], vec![]).unwrap()
}

fn message(r: crate::Result<Value>) -> String {
    crate::error_message(&r.unwrap_err())
}

#[test]
fn namedtuple_fields_items_and_text() {
    let c = ctx();
    let p = load(1, 2);
    assert_eq!(repr::of(&c, &p).unwrap(), "LoadBase(location=1, vector=2)");
    assert_eq!(show(attr::get(&c, &p, "location").unwrap()), "1");
    assert_eq!(show(attr::get(&c, &p, "vector").unwrap()), "2");
    assert_eq!(show(slot::get_item(&c, &p, &Value::int(-1)).unwrap()), "2");
    assert_eq!(slot::len(&c, &p).unwrap(), 2);
    assert!(slot::contains(&c, &p, &Value::int(1)).unwrap());
    let fields = attr::get(&c, &p, "_fields").unwrap();
    assert_eq!(repr::of(&c, &fields).unwrap(), "('location', 'vector')");
    let d = attr::call(&c, &p, "_asdict", vec![]).unwrap();
    assert_eq!(repr::of(&c, &d).unwrap(), "{'location': 1, 'vector': 2}");
    let r = attr::call_kw(
        &c,
        &p,
        "_replace",
        vec![],
        vec![("vector".into(), Value::int(5))],
    )
    .unwrap();
    assert_eq!(repr::of(&c, &r).unwrap(), "LoadBase(location=1, vector=5)");
    assert_eq!(
        show(attr::call(&c, &p, "count", vec![Value::int(1)]).unwrap()),
        "1"
    );
    assert_eq!(
        show(attr::call(&c, &p, "index", vec![Value::int(2)]).unwrap()),
        "1"
    );
    assert_eq!(
        repr::of(&c, &attr::call(&c, &p, "__getnewargs__", vec![]).unwrap()).unwrap(),
        "(1, 2)"
    );
    // The instance also has a `__dict__`.
    attr::set(&c, &p, "extra", Value::int(3)).unwrap();
    assert_eq!(show(attr::get(&c, &p, "extra").unwrap()), "3");
}

#[test]
fn constructor_and_descriptor_errors_are_cpythons() {
    let c = ctx();
    assert_eq!(
        message(construct(LOAD, vec![Value::int(1)], vec![])),
        "LoadBase.__new__() missing 1 required positional argument: 'vector'"
    );
    assert_eq!(
        message(construct(LOAD, vec![], vec![])),
        "LoadBase.__new__() missing 2 required positional arguments: 'location' and 'vector'"
    );
    assert_eq!(
        message(construct(
            LOAD,
            vec![Value::int(1), Value::int(2), Value::int(3)],
            vec![]
        )),
        "LoadBase.__new__() takes 3 positional arguments but 4 were given"
    );
    assert_eq!(
        message(construct(
            LOAD,
            vec![Value::int(1)],
            vec![
                ("vector".into(), Value::int(2)),
                ("x".into(), Value::int(3))
            ]
        )),
        "LoadBase.__new__() got an unexpected keyword argument 'x'"
    );
    let p = load(1, 2);
    let e = attr::set(&c, &p, "location", Value::int(3)).unwrap_err();
    assert_eq!(crate::error_message(&e), "can't set attribute");
    let e = slot::set_item(&c, &p, Value::int(0), Value::int(1)).unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "'LoadBase' object does not support item assignment"
    );
    // The table's `__add__`/`__mul__`, reading `other.__class__.__name__`
    // of a primitive natively.
    assert_eq!(
        message(attr::call(&c, &p, "__add__", vec![Value::int(1)])),
        "unsupported operand type(s) for +: 'LoadBase' and 'int'"
    );
    assert_eq!(
        message(attr::call(&c, &p, "__mul__", vec![Value::None])),
        "unsupported operand type(s) for *: 'LoadBase' and 'NoneType'"
    );
}

#[test]
fn equality_hash_and_keys_are_the_tuples() {
    let c = ctx();
    let (p, q) = (load(1, 2), load(1, 2));
    let t = Value::Tuple(vec![Value::int(1), Value::int(2)]);
    assert!(crate::object::compare::equal(&c, &p, &q).unwrap());
    assert!(crate::object::compare::equal(&c, &p, &t).unwrap());
    assert_eq!(key::hash(&p).unwrap(), key::hash(&t).unwrap());
    let d = crate::object::dict::new(crate::object::dict::Flavor::Dict);
    crate::object::dict::set_item(&c, &d, p.clone(), Value::str("p")).unwrap();
    assert_eq!(
        show(crate::object::dict::get_item(&c, &d, &t).unwrap()),
        "'p'"
    );
    assert_eq!(
        show(crate::object::dict::get_item(&c, &d, &q).unwrap()),
        "'p'"
    );
}

#[test]
fn copies_reconstruct_through_new() {
    let c = ctx();
    let p = load(1, 2);
    attr::set(&c, &p, "extra", Value::int(3)).unwrap();
    for copied in [copy::shallow(&c, &p).unwrap(), copy::deep(&c, &p).unwrap()] {
        assert_eq!(
            repr::of(&c, &copied).unwrap(),
            "LoadBase(location=1, vector=2)"
        );
        assert_eq!(show(attr::get(&c, &copied, "extra").unwrap()), "3");
        assert!(crate::object::compare::equal(&c, &copied, &p).unwrap());
    }
}

#[test]
fn subclass_new_reaches_the_namedtuple_new_through_super() {
    let c = ctx();
    let child = construct(
        "sympy_bela._probes.LoadChildProbe",
        vec![Value::int(1), Value::int(2)],
        vec![],
    )
    .unwrap();
    // The namedtuple repr names the current class.
    assert_eq!(
        repr::of(&c, &child).unwrap(),
        "LoadChildProbe(location=1, vector=2)"
    );
    assert_eq!(show(attr::get(&c, &child, "vector").unwrap()), "2");
    // `_replace` builds `type(self)` through `tuple.__new__`, not its `__new__`.
    let r = attr::call_kw(
        &c,
        &child,
        "_replace",
        vec![],
        vec![("location".into(), Value::int(0))],
    )
    .unwrap();
    assert_eq!(
        repr::of(&c, &r).unwrap(),
        "LoadChildProbe(location=0, vector=2)"
    );
    // `object.__new__` refuses a tuple subclass.
    let spec = class::spec(LOAD).unwrap();
    let e = base::call_on_class(
        &c,
        base::Base::Named("builtins", "object"),
        "__new__",
        vec![Value::ClassIdentity(spec.identity())],
        vec![],
    )
    .unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "object.__new__(LoadBase) is not safe, use tuple.__new__()"
    );
}

#[test]
fn plain_tuple_subclass() {
    let c = ctx();
    let items = Value::List(vec![Value::int(1), Value::str("a")]);
    let t = construct("sympy_bela._probes.TupleProbe", vec![items], vec![]).unwrap();
    assert_eq!(repr::of(&c, &t).unwrap(), "(1, 'a')");
    assert_eq!(slot::len(&c, &t).unwrap(), 2);
    let empty = construct("sympy_bela._probes.TupleProbe", vec![], vec![]).unwrap();
    assert_eq!(repr::of(&c, &empty).unwrap(), "()");
    let spec = class::spec("sympy_bela._probes.TupleProbe").unwrap();
    let named = base::call_on_class(
        &c,
        base::Base::Named("builtins", "tuple"),
        "__new__",
        vec![
            Value::ClassIdentity(spec.identity()),
            Value::Tuple(vec![Value::int(7)]),
        ],
        vec![],
    )
    .unwrap();
    assert_eq!(repr::of(&c, &named).unwrap(), "(7,)");
}

#[test]
fn primitive_class_metadata_is_native() {
    // G3 residue: `_obj_attr_get(42, '__class__')`.
    let c = ctx();
    let cls = attr::get(&c, &Value::int(42), "__class__").unwrap();
    assert_eq!(show(attr::get(&c, &cls, "__name__").unwrap()), "'int'");
    let none = attr::get(&c, &Value::None, "__class__").unwrap();
    assert_eq!(
        show(attr::get(&c, &none, "__name__").unwrap()),
        "'NoneType'"
    );
    assert_eq!(
        show(attr::get(&c, &none, "__module__").unwrap()),
        "'builtins'"
    );
}

#[test]
fn attrgetter_values_are_native_callables() {
    // G23 (AssocOpDispatcher's `_handlergetter`).
    let c = ctx();
    let g = crate::object::attrgetter::attrgetter(&c, &[Value::str("__class__.__name__")]).unwrap();
    assert_eq!(show(g.clone()), "operator.attrgetter('__class__.__name__')");
    let r = crate::object::callable::call(&c, &g, &[load(1, 2)], &[])
        .unwrap()
        .unwrap();
    assert_eq!(show(r), "'LoadBase'");
    let copied = copy::shallow(&c, &g).unwrap();
    assert!(!crate::object::compare::equal(&c, &copied, &g).unwrap());
    assert_eq!(show(copied), "operator.attrgetter('__class__.__name__')");
    let e = crate::object::attrgetter::attrgetter(&c, &[Value::int(1)]).unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "attribute name must be a string, not 'int'"
    );
}

#[test]
fn starred_calls_unpack_with_cpythons_diagnostic() {
    // G20: `sin(*None, evaluate=False)`.
    let c = ctx();
    let sin = Value::Function(bela_core::raw::FunctionRef::Builtin(bela_core::Func::Sin));
    let kw = || vec![("evaluate".to_string(), Value::Bool(false))];
    let r = base::call_star(&c, &sin, &Value::Tuple(vec![Value::int(0)]), kw()).unwrap();
    assert_eq!(show(r), "sin(0)");
    let e = base::call_star(&c, &sin, &Value::None, kw()).unwrap_err();
    assert!(
        crate::error_message(&e)
            .ends_with("sin() argument after * must be an iterable, not NoneType"),
        "{}",
        crate::error_message(&e)
    );
}
