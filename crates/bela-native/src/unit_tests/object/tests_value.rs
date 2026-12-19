//! Native attribute and method lookup on engine values (contract A6.4):
//! the probes the lanes recorded, now answered by the value's SymPy
//! classes in the shared table. Expected values are SymPy 1.14's.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, repr};
use crate::{Ctx, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use super::tests::ctx;

fn x() -> bela_core::Expr {
    bela_core::Context::global().symbol("x")
}

fn get(c: &Ctx<'_>, v: &Value, name: &str) -> crate::Result<Value> {
    attr::get(c, v, name)
}

#[test]
fn expression_flags_metadata_and_methods() {
    let c = ctx();
    let core = bela_core::Context::global();
    let one = core.integer(bela_core::Integer::from(1));
    let sum = Value::Expr(core.add(vec![x(), one]).unwrap());
    assert!(matches!(
        get(&c, &sum, "is_Add").unwrap(),
        Value::Bool(true)
    ));
    assert!(matches!(
        get(&c, &sum, "is_Mul").unwrap(),
        Value::Bool(false)
    ));
    let sym = Value::Expr(x());
    assert!(matches!(
        get(&c, &sym, "is_Symbol").unwrap(),
        Value::Bool(true)
    ));
    assert!(matches!(
        get(&c, &sym, "is_Atom").unwrap(),
        Value::Bool(true)
    ));
    // `free_symbols` is a set; `as_ordered_terms` the table method.
    let free = get(&c, &sym, "free_symbols").unwrap();
    assert_eq!(repr::of(&c, &free).unwrap(), "{x}");
    let terms = attr::call(&c, &sum, "as_ordered_terms", vec![]).unwrap();
    assert_eq!(terms.py_repr().unwrap(), "[x, 1]");
    // A bound method value, callable later.
    let bound = get(&c, &sum, "as_ordered_terms").unwrap();
    assert!(crate::object::callable::of(&bound).is_some());
    let e = get(&c, &sym, "no_such_attribute").unwrap_err();
    assert!(matches!(
        e,
        crate::NativeError::Core(bela_core::Error::Attribute(_))
    ));
}

#[test]
fn domains_and_elements() {
    let c = ctx();
    let qq = Value::Domain(bela_polys::domain::Dom::QQ);
    let field = attr::call(&c, &qq, "get_field", vec![]).unwrap();
    assert_eq!(field.py_repr().unwrap(), "QQ");
    let zero = get(&c, &qq, "zero").unwrap();
    let one = get(&c, &qq, "one").unwrap();
    assert_eq!(c.host.repr(&zero).unwrap(), "MPQ(0,1)");
    assert_eq!(c.host.repr(&one).unwrap(), "MPQ(1,1)");
    let half = Value::Elem(std::sync::Arc::new(crate::value::Element {
        rational_source: Default::default(),
        parent: None,
        dom: bela_polys::domain::Dom::QQ,
        coef: bela_polys::domain::Coef::Rat(num_rational::BigRational::new(1.into(), 2.into())),
    }));
    assert_eq!(get(&c, &half, "numerator").unwrap().py_repr().unwrap(), "1");
    assert_eq!(
        get(&c, &half, "denominator").unwrap().py_repr().unwrap(),
        "2"
    );
    // `QQ.convert` as a value (EllipticCurvePoint keeps it).
    let convert = get(&c, &qq, "convert").unwrap();
    assert!(crate::object::callable::of(&convert).is_some());
}

/// Class-namespace authority (contract A7.7): once a runtime registers its
/// class object, a native instance's class attributes and the kernels'
/// `Cls.attr` reads and writes go to that object.
mod class_view {
    use super::*;
    use crate::object::base::{self, Base};
    use crate::object::class::{self, ClassAttrs, ClassSpec, HostClass};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Default)]
    struct FakeClass(Mutex<HashMap<String, Value>>);
    impl HostClass for FakeClass {
        fn get(&self, name: &str) -> crate::Result<Option<Value>> {
            Ok(self.0.lock().unwrap().get(name).cloned())
        }
        fn set(&self, name: &str, value: Value) -> crate::Result<()> {
            self.0.lock().unwrap().insert(name.into(), value);
            Ok(())
        }
        fn del(&self, name: &str) -> crate::Result<()> {
            self.0.lock().unwrap().remove(name);
            Ok(())
        }
    }

    static PROBE: ClassSpec = ClassSpec {
        key: "tests.ViewProbe",
        name: "ViewProbe",
        module: "tests",
        properties: &[],
        methods: &[],
    };
    #[allow(dead_code)]
    static ATTRS: ClassAttrs = ClassAttrs {
        class: &PROBE,
        attrs: &[("labels", || Value::List(vec![]))],
    };

    #[test]
    fn the_runtime_class_is_the_namespace() {
        let c = ctx();
        let obj = Value::Shared(crate::object::instance::new(&PROBE, PROBE.identity()).object());
        // Without a view: the native namespace (empty here).
        assert!(attr::get(&c, &obj, "labels").is_err());
        base::class_set(&c, Base::Native(&PROBE), "count", Value::int(1)).unwrap();
        assert_eq!(
            base::class_get(&c, Base::Native(&PROBE), "count")
                .unwrap()
                .py_repr()
                .unwrap(),
            "1"
        );
        // A runtime installs the class: its object answers from now on.
        let view = Arc::new(FakeClass::default());
        view.set("labels", Value::str("caller-rebound")).unwrap();
        class::set_class_view(&PROBE, view.clone());
        assert_eq!(
            attr::get(&c, &obj, "labels").unwrap().py_repr().unwrap(),
            "'caller-rebound'"
        );
        // `Cls._count += 1` from a native kernel writes the runtime class.
        assert!(base::class_get(&c, Base::Native(&PROBE), "count").is_err());
        base::class_set(&c, Base::Native(&PROBE), "count", Value::int(7)).unwrap();
        assert_eq!(view.get("count").unwrap().unwrap().py_repr().unwrap(), "7");
        // An instance entry still shadows the class attribute.
        attr::set(&c, &obj, "labels", Value::int(3)).unwrap();
        assert_eq!(
            attr::get(&c, &obj, "labels").unwrap().py_repr().unwrap(),
            "3"
        );
        base::class_del(&c, Base::Native(&PROBE), "count").unwrap();
        assert!(view.get("count").unwrap().is_none());
    }
}

#[test]
fn runtime_text_is_projected_only_when_consumed_not_when_read() {
    use crate::object::{
        class::{self, ClassSpec, HostClass},
        instance,
    };
    use std::sync::Arc;
    static SPEC: ClassSpec = ClassSpec {
        key: "tests.RuntimeTextProjection",
        name: "RuntimeTextProjection",
        module: "tests",
        properties: &[],
        methods: &[],
    };
    #[derive(Debug)]
    struct Namespace(Value);
    impl HostClass for Namespace {
        fn string_result(&self, value: &Value, _: &str) -> crate::Result<Option<String>> {
            Ok(match value {
                Value::Foreign(value) => value.downcast_ref::<String>().cloned(),
                _ => None,
            })
        }
        fn get(&self, name: &str) -> crate::Result<Option<Value>> {
            Ok((name == "alias").then(|| self.0.clone()))
        }
        fn set(&self, _: &str, _: Value) -> crate::Result<()> {
            unreachable!()
        }
        fn del(&self, _: &str) -> crate::Result<()> {
            unreachable!()
        }
    }
    let c = ctx();
    let original = Value::Foreign(Arc::new("caller-owned-text".to_string()));
    class::set_class_view(&SPEC, Arc::new(Namespace(original.clone())));
    let owner = Value::Shared(instance::new(&SPEC, SPEC.identity()).object());
    let read = attr::get(&c, &owner, "alias").unwrap();
    let assert_same = |left: &Value, right: &Value| match (left, right) {
        (Value::Foreign(left), Value::Foreign(right)) => assert!(Arc::ptr_eq(left, right)),
        _ => panic!("runtime text must stay a retained foreign object"),
    };
    assert_same(&original, &read);
    assert_eq!(
        repr::string_result(&c, &owner, &read, "__str__").unwrap(),
        "caller-owned-text"
    );
    assert_same(&original, &attr::get(&c, &owner, "alias").unwrap());
    assert!(
        repr::string_result(&c, &owner, &Value::int(3), "__str__")
            .unwrap_err()
            .to_string()
            .contains("type int")
    );
}
