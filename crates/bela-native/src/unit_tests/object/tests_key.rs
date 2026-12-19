//! The content key protocol (contract A2.4): native instances whose class
//! registers `__eq__`/`__hash__` (SymPy's `Literal`, `Boundary`, codegen's
//! `Token`) coalesce in engine dicts and sets by their own equality, with
//! every comparison run with no table lock held; `object.__hash__`/`__eq__`
//! are native descriptors; function classes are keys.
use crate::object::base::{self, Base};
use crate::object::class::{self, ClassSpec};
use crate::object::{attr, compare, dict, instance, key, set};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};

use super::tests::ctx;

/// `Literal.__eq__`: same class, equal `lit` and `is_Not`.
fn eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, other) = (a.value(0), a.value(1));
    if instance::of(&other).is_none() {
        return Ok(Value::NotImplemented);
    }
    let mut same = true;
    for field in ["lit", "is_Not"] {
        let (x, y) = (attr::get(c, &this, field)?, attr::get(c, &other, field)?);
        same &= compare::equal(c, &x, &y)?;
    }
    Ok(Value::Bool(same))
}

/// `Literal.__hash__`: `hash((type(self).__name__, self.lit, self.is_Not))`.
fn hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let t = Value::Tuple(vec![
        Value::str("Literal"),
        attr::get(c, &this, "lit")?,
        attr::get(c, &this, "is_Not")?,
    ]);
    Ok(Value::int(key::hash(&t)?))
}

static EQ: Op = Op::method(
    "KeyProbe.__eq__",
    "tests.KeyProbe.__eq__",
    "KeyProbe",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    eq,
)
.borrow_objects();
static HASH: Op = Op::method(
    "KeyProbe.__hash__",
    "tests.KeyProbe.__hash__",
    "KeyProbe",
    &[pos("self", Ty::Any)],
    Ty::Any,
    hash,
)
.borrow_objects();
static PROBE: ClassSpec = ClassSpec {
    key: "tests.KeyProbe",
    name: "KeyProbe",
    module: "tests",
    properties: &[],
    methods: &[&EQ, &HASH],
};
/// A Basic-backed class comparing a field that is not an argument
/// (`String.text`), with `Basic.__hash__` (the node's).
static FIELD: ClassSpec = ClassSpec {
    key: "tests.FieldProbe",
    name: "FieldProbe",
    module: "tests",
    properties: &[],
    methods: &[&FIELD_EQ],
};
fn field_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y) = (
        attr::get(c, &a.value(0), "text")?,
        attr::get(c, &a.value(1), "text")?,
    );
    Ok(Value::Bool(compare::equal(c, &x, &y)?))
}
static FIELD_EQ: Op = Op::method(
    "FieldProbe.__eq__",
    "tests.FieldProbe.__eq__",
    "FieldProbe",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    field_eq,
)
.borrow_objects();

fn literal(c: &Ctx<'_>, lit: &str, negated: bool) -> Value {
    let v = Value::Shared(instance::new(&PROBE, PROBE.identity()).object());
    attr::set(c, &v, "lit", Value::str(lit)).unwrap();
    attr::set(c, &v, "is_Not", Value::Bool(negated)).unwrap();
    v
}

fn same(a: &Value, b: &Value) -> bool {
    matches!((a, b), (Value::Shared(x), Value::Shared(y)) if x.is(y))
}

#[test]
fn registered_hash_and_eq_make_content_keys() {
    let c = ctx();
    let (a, b, n) = (
        literal(&c, "x", false),
        literal(&c, "x", false),
        literal(&c, "x", true),
    );
    assert!(key::is_content_key(&a));
    assert_eq!(key::hash(&a).unwrap(), key::hash(&b).unwrap());
    assert_ne!(key::hash(&a).unwrap(), key::hash(&n).unwrap());
    // A dict: `d[a] = 1; d[b] = 2` replaces the value and keeps key `a`.
    let d = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &d, a.clone(), Value::int(1)).unwrap();
    dict::set_item(&c, &d, b.clone(), Value::int(2)).unwrap();
    dict::set_item(&c, &d, n.clone(), Value::int(3)).unwrap();
    assert_eq!(dict::len(&c, &d).unwrap(), 2);
    assert_eq!(dict::get_item(&c, &d, &b).unwrap().py_repr().unwrap(), "2");
    assert!(dict::contains(&c, &d, &b).unwrap());
    let items = dict::items(&c, &d).unwrap();
    assert!(same(&items[0].0, &a));
    assert_eq!(dict::pop(&c, &d, &b, None).unwrap().py_repr().unwrap(), "2");
    assert_eq!(dict::len(&c, &d).unwrap(), 1);
    // A set: built, added to, searched and discarded by content.
    let s = set::from_items(&c, set::Flavor::Set, vec![a.clone(), b.clone(), n.clone()]).unwrap();
    assert_eq!(set::len(&c, &s).unwrap(), 2);
    set::add(&c, &s, literal(&c, "x", false)).unwrap();
    assert_eq!(set::len(&c, &s).unwrap(), 2);
    assert!(set::contains(&c, &s, &b).unwrap());
    let sv = Value::Shared(s.object());
    attr::call(
        &c,
        &sv,
        "update",
        vec![Value::List(vec![b.clone(), literal(&c, "y", false)])],
    )
    .unwrap();
    assert_eq!(set::len(&c, &s).unwrap(), 3);
    assert!(set::discard(&c, &s, &b).unwrap());
    assert_eq!(set::len(&c, &s).unwrap(), 2);
    assert!(!set::contains(&c, &s, &a).unwrap());
}

#[test]
fn a_hash_must_be_an_integer() {
    fn bad(_: &Ctx<'_>, _: &Args) -> Result<Value> {
        Ok(Value::str("no"))
    }
    static BAD: Op = Op::method(
        "BadHash.__hash__",
        "tests.BadHash.__hash__",
        "BadHash",
        &[pos("self", Ty::Any)],
        Ty::Any,
        bad,
    );
    static BAD_CLASS: ClassSpec = ClassSpec {
        key: "tests.BadHash",
        name: "BadHash",
        module: "tests",
        properties: &[],
        methods: &[&BAD],
    };
    let v = Value::Shared(instance::new(&BAD_CLASS, BAD_CLASS.identity()).object());
    let e = key::hash(&v).unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "__hash__ method should return an integer"
    );
}

#[test]
fn a_basic_backed_class_with_its_own_eq_compares_its_fields() {
    let c = ctx();
    let make = |text: &str| {
        let v = class::basic_new(&c, &FIELD, &FIELD.identity(), &[]).unwrap();
        attr::set(&c, &v, "text", Value::str(text)).unwrap();
        v
    };
    let (a, b, a2) = (make("a"), make("b"), make("a"));
    // One node (no arguments), yet unequal by the class's own `__eq__`.
    assert_eq!(a.to_expr(), b.to_expr());
    assert!(!compare::equal(&c, &a, &b).unwrap());
    assert!(compare::equal(&c, &a, &a2).unwrap());
    assert!(!key::equal(&a, &b));
    // Two dict entries; the equal one finds the first.
    let d = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &d, a.clone(), Value::int(1)).unwrap();
    dict::set_item(&c, &d, b.clone(), Value::int(2)).unwrap();
    assert_eq!(dict::len(&c, &d).unwrap(), 2);
    assert_eq!(dict::get_item(&c, &d, &a2).unwrap().py_repr().unwrap(), "1");
}

#[test]
fn object_hash_and_eq_descriptors() {
    let c = ctx();
    let object = Base::Named("builtins", "object");
    let a = literal(&c, "x", false);
    let b = literal(&c, "x", false);
    let h = base::call_on_class(&c, object, "__hash__", vec![a.clone()], vec![]).unwrap();
    let Value::Shared(o) = &a else { unreachable!() };
    assert_eq!(
        h.py_repr().unwrap(),
        ((o.identity() >> 4) as i64).to_string()
    );
    let e = base::call_on_class(&c, object, "__hash__", vec![a.clone(), b.clone()], vec![])
        .unwrap_err();
    assert_eq!(crate::error_message(&e), "expected 0 arguments, got 1");
    let e = base::call_on_class(&c, object, "__hash__", vec![], vec![]).unwrap_err();
    assert_eq!(
        crate::error_message(&e),
        "descriptor '__hash__' of 'object' object needs an argument"
    );
    let eq = |x: &Value, y: &Value, name: &str| {
        base::call_on_class(&c, object, name, vec![x.clone(), y.clone()], vec![]).unwrap()
    };
    assert!(matches!(eq(&a, &a, "__eq__"), Value::Bool(true)));
    assert!(matches!(eq(&a, &b, "__eq__"), Value::NotImplemented));
    assert!(matches!(eq(&a, &a, "__ne__"), Value::Bool(false)));
    let e = base::call_on_class(&c, object, "__eq__", vec![a], vec![]).unwrap_err();
    assert_eq!(crate::error_message(&e), "expected 1 argument, got 0");
}

#[test]
fn function_classes_are_keys() {
    let c = ctx();
    let besselj = Value::Function(crate::function_classes::known("besselj").unwrap());
    let bessely = Value::Function(crate::function_classes::known("bessely").unwrap());
    let d = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &d, besselj.clone(), Value::int(1)).unwrap();
    dict::set_item(&c, &d, bessely.clone(), Value::int(2)).unwrap();
    assert!(dict::contains(&c, &d, &besselj).unwrap());
    assert_eq!(dict::len(&c, &d).unwrap(), 2);
    let s = set::from_items(
        &c,
        set::Flavor::Set,
        vec![besselj.clone(), besselj.clone(), bessely],
    )
    .unwrap();
    assert_eq!(set::len(&c, &s).unwrap(), 2);
    assert!(key::equal(&besselj, &besselj.clone()));
}

/// The proof class: `sympy.assumptions.cnf.Literal`, built natively (no
/// runtime), as dict keys, set members, frozenset clauses and in set
/// algebra between content-keyed sets.
mod literal {
    use super::*;
    use crate::class_identity::Identity;

    fn lit(c: &Ctx<'_>, args: Vec<Value>) -> Value {
        let spec = class::spec("sympy.assumptions.cnf.Literal").unwrap();
        Identity::construct(&spec.identity(), c, &args, &[]).unwrap()
    }
    fn x() -> Value {
        Value::Expr(bela_core::Context::global().symbol("x"))
    }
    fn text(c: &Ctx<'_>, v: &Value) -> String {
        crate::object::repr::of(c, v).unwrap()
    }
    fn frozen(c: &Ctx<'_>, items: Vec<Value>) -> Value {
        Value::Shared(
            set::from_items(c, set::Flavor::FrozenSet, items)
                .unwrap()
                .object(),
        )
    }

    #[test]
    fn construction_invert_text() {
        let c = ctx();
        let a = lit(&c, vec![x()]);
        assert_eq!(text(&c, &a), "Literal(x, False)");
        // `Literal(literal)` is that literal; `Literal(literal, True)` its inverse.
        assert!(same(&lit(&c, vec![a.clone()]), &a));
        let n = lit(&c, vec![a.clone(), Value::Bool(true)]);
        assert_eq!(text(&c, &n), "Literal(x, True)");
        let inv = attr::call(&c, &a, "__invert__", vec![]).unwrap();
        assert_eq!(text(&c, &inv), "Literal(x, True)");
        // `Literal(Not(x))` unwraps the negation.
        let not_x = Value::Expr(
            bela_core::Context::global()
                .not(&bela_core::Context::global().symbol("x"))
                .unwrap(),
        );
        let m = lit(&c, vec![not_x]);
        assert_eq!(text(&c, &m), "Literal(x, True)");
        assert!(compare::equal(&c, &m, &n).unwrap());
        assert!(!compare::equal(&c, &m, &a).unwrap());
        assert_eq!(attr::get(&c, &a, "arg").unwrap().py_repr().unwrap(), "x");
    }

    #[test]
    fn content_keyed_set_algebra() {
        let c = ctx();
        let (a, b, n) = (
            lit(&c, vec![x()]),
            lit(&c, vec![x()]),
            lit(&c, vec![x(), Value::Bool(true)]),
        );
        let mine = Value::Shared(
            set::from_items(&c, set::Flavor::Set, vec![a.clone(), n])
                .unwrap()
                .object(),
        );
        let other = Value::Shared(
            set::from_items(&c, set::Flavor::Set, vec![b.clone()])
                .unwrap()
                .object(),
        );
        let and = attr::call(&c, &mine, "intersection", vec![other.clone()]).unwrap();
        assert_eq!(text(&c, &and), "{Literal(x, False)}");
        let minus = attr::call(&c, &mine, "difference", vec![other.clone()]).unwrap();
        assert_eq!(text(&c, &minus), "{Literal(x, True)}");
        let sym = attr::call(&c, &mine, "symmetric_difference", vec![other.clone()]).unwrap();
        assert_eq!(text(&c, &sym), "{Literal(x, True)}");
        let sub = attr::call(&c, &other, "issubset", vec![mine.clone()]).unwrap();
        assert!(matches!(sub, Value::Bool(true)));
        // Clauses: frozensets of equal literals are one clause.
        let (fa, fb) = (frozen(&c, vec![a.clone()]), frozen(&c, vec![b.clone()]));
        assert!(compare::equal(&c, &fa, &fb).unwrap());
        assert_eq!(key::hash(&fa).unwrap(), key::hash(&fb).unwrap());
        let clauses = set::from_items(&c, set::Flavor::Set, vec![fa.clone()]).unwrap();
        set::add(&c, &clauses, fb.clone()).unwrap();
        assert_eq!(set::len(&c, &clauses).unwrap(), 1);
        assert!(set::contains(&c, &clauses, &fb).unwrap());
        // `(a, b)` rule keys (FactRules' `_rules_seen`).
        let d = dict::new(dict::Flavor::Dict);
        dict::set_item(
            &c,
            &d,
            Value::Tuple(vec![a.clone(), Value::int(1)]),
            Value::int(1),
        )
        .unwrap();
        assert!(dict::contains(&c, &d, &Value::Tuple(vec![b.clone(), Value::int(1)])).unwrap());
        // In-place symmetric difference finds the stored equal literal.
        let s = set::from_items(&c, set::Flavor::Set, vec![a]).unwrap();
        set::update(
            &c,
            &s,
            "symmetric_difference_update",
            &[Value::List(vec![b])],
        )
        .unwrap();
        assert_eq!(set::len(&c, &s).unwrap(), 0);
    }
}
