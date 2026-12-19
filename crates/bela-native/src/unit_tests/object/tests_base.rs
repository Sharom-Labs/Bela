//! Explicit base-class and `super()` calls (`object::base`): native
//! resolution without a runtime, and the live runtime binding with one.
use std::sync::{Arc, Mutex};

use crate::object::base::{self, Base};
use crate::object::{attr, class, dict};
use crate::ops::codegen_optim::{OPTIMIZATION, REPLACE_OPTIM};
use crate::{Ctx, Host, NativeHost, Value};

fn ctx() -> Ctx<'static> {
    Ctx::new(bela_core::Context::global(), &NativeHost)
}

fn construct(c: &Ctx<'_>, key: &str, args: &[Value], kwargs: &[(String, Value)]) -> Value {
    let spec = class::spec(key).unwrap();
    crate::class_identity::Identity::construct(&spec.identity(), c, args, kwargs).unwrap()
}

fn text(v: Value) -> String {
    v.py_repr().unwrap()
}

fn error(r: crate::Result<Value>) -> String {
    r.err().map(|e| e.to_string()).unwrap_or_default()
}

#[test]
fn native_super_runs_the_base_initializer() {
    let c = ctx();
    let o = construct(
        &c,
        "sympy.codegen.rewriting.ReplaceOptim",
        &[Value::int(1), Value::int(2)],
        &[("priority".into(), Value::int(5))],
    );
    assert_eq!(text(attr::get(&c, &o, "priority").unwrap()), "5");
    assert_eq!(text(attr::get(&c, &o, "cost_function").unwrap()), "None");
    assert_eq!(text(attr::get(&c, &o, "query").unwrap()), "1");
    // `vars(o)` in SymPy's order: the base's fields first.
    let d = crate::object::instance::dict(&crate::object::instance::of(&o).unwrap()).unwrap();
    let names: Vec<_> = dict::items(&c, &d)
        .unwrap()
        .into_iter()
        .map(|(k, _)| k.py_repr().unwrap())
        .collect();
    assert_eq!(
        names,
        ["'cost_function'", "'priority'", "'query'", "'value'"]
    );
    // An unexpected keyword reaches the base, which rejects it.
    let spec = class::spec("sympy.codegen.rewriting.ReplaceOptim").unwrap();
    let bad = crate::class_identity::Identity::construct(
        &spec.identity(),
        &c,
        &[Value::int(1), Value::int(2)],
        &[("bogus".into(), Value::int(1))],
    );
    assert!(error(bad).contains("unexpected keyword argument 'bogus'"));
}

#[test]
fn native_base_calls_resolve_over_the_native_mro() {
    let c = ctx();
    let o = construct(
        &c,
        "sympy.codegen.rewriting.ReplaceOptim",
        &[Value::int(1), Value::int(2)],
        &[],
    );
    // `Optimization.__init__(o, None, 7)` and the inherited lookup through
    // the subclass (`ReplaceOptim.__init__` is its own).
    base::call_on_class(
        &c,
        Base::Native(&OPTIMIZATION),
        "__init__",
        vec![o.clone(), Value::None, Value::int(7)],
        vec![],
    )
    .unwrap();
    assert_eq!(text(attr::get(&c, &o, "priority").unwrap()), "7");
    assert!(class::find_method(&REPLACE_OPTIM, "cheapest").is_some());
    // Missing class attributes and `object.__init__`.
    let missing = base::call_on_class(
        &c,
        Base::Native(&OPTIMIZATION),
        "nope",
        vec![o.clone()],
        vec![],
    );
    assert_eq!(
        error(missing),
        "type object 'Optimization' has no attribute 'nope'"
    );
    let object = Base::Named("builtins", "object");
    assert_eq!(
        text(base::call_on_class(&c, object, "__init__", vec![o.clone()], vec![]).unwrap()),
        "None"
    );
    assert!(
        error(base::call_on_class(
            &c,
            object,
            "__init__",
            vec![o.clone(), Value::int(1)],
            vec![]
        ))
        .contains("object.__init__() takes exactly one argument")
    );
    // `super(Optimization, o).__init__()` is `object.__init__`.
    assert_eq!(
        text(
            base::call_super(
                &c,
                &o,
                Base::Native(&OPTIMIZATION),
                "__init__",
                vec![],
                vec![]
            )
            .unwrap()
        ),
        "None"
    );
    assert_eq!(
        error(base::call_super(
            &c,
            &o,
            Base::Native(&OPTIMIZATION),
            "cheapest",
            vec![],
            vec![]
        )),
        "'super' object has no attribute 'cheapest'"
    );
    // `dict.get(d, k, default)` on an engine dict, natively.
    let d = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let got = base::call_on_class(
        &c,
        Base::Named("builtins", "dict"),
        "get",
        vec![d, Value::int(1), Value::int(9)],
        vec![],
    )
    .unwrap();
    assert_eq!(text(got), "9");
}

/// A runtime that records the lookups a live binding performs.
#[derive(Default)]
struct Recorder(Mutex<Vec<String>>);
impl Recorder {
    fn log(&self, s: String) {
        self.0.lock().unwrap().push(s);
    }
}
fn tag(v: &Value) -> String {
    match v {
        Value::Str(s) => s.to_string(),
        Value::Foreign(f) => f.downcast_ref::<String>().cloned().unwrap_or_default(),
        v => v.py_repr().unwrap_or_default(),
    }
}
fn foreign(s: String) -> Value {
    Value::Foreign(Arc::new(s))
}
impl Host for Recorder {
    fn exports_containers(&self) -> bool {
        true
    }
    fn module_value(&self, module: &str, name: &str, _: Value) -> crate::Result<Value> {
        self.log(format!("global {module}.{name}"));
        Ok(foreign(format!("{module}.{name}")))
    }
    fn native_class_object(&self, spec: &'static class::ClassSpec) -> crate::Result<Option<Value>> {
        self.log(format!("registered {}", spec.name));
        Ok(Some(foreign(format!("<class {}>", spec.name))))
    }
    fn borrow_attr(&self, v: &Value, name: &str) -> crate::Result<Value> {
        self.log(format!("getattr {} {name}", tag(v)));
        Ok(foreign(format!("{}.{name}", tag(v))))
    }
    fn call_function(
        &self,
        module: &str,
        name: &str,
        args: Vec<Value>,
        _: Vec<(String, Value)>,
    ) -> crate::Result<Value> {
        let args: Vec<_> = args.iter().map(tag).collect();
        self.log(format!("call {module}.{name}({})", args.join(", ")));
        Ok(foreign(format!("{name}({})", args.join(", "))))
    }
    fn call_kw(
        &self,
        f: &Value,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> crate::Result<Value> {
        let mut text: Vec<_> = args.iter().map(tag).collect();
        text.extend(kwargs.iter().map(|(k, v)| format!("{k}={}", tag(v))));
        self.log(format!("call {}({})", tag(f), text.join(", ")));
        if tag(f) == "builtins.super" {
            return Ok(foreign(format!("super({})", text.join(", "))));
        }
        Ok(Value::None)
    }
}

#[test]
fn a_runtime_reads_the_binding_at_every_call() {
    let host = Recorder::default();
    let c = Ctx::new(bela_core::Context::global(), &host);
    let this = foreign("self".into());
    for _ in 0..2 {
        base::call_on_class(
            &c,
            Base::Named("collections.abc", "MutableMapping.Inner"),
            "update",
            vec![this.clone(), Value::int(1)],
            vec![("k".into(), Value::int(2))],
        )
        .unwrap();
    }
    base::call_super(
        &c,
        &this,
        Base::Native(&REPLACE_OPTIM),
        "__init__",
        vec![],
        vec![("priority".into(), Value::int(3))],
    )
    .unwrap();
    let once = [
        "global collections.abc.MutableMapping",
        "getattr collections.abc.MutableMapping Inner",
        "getattr collections.abc.MutableMapping.Inner update",
        "call collections.abc.MutableMapping.Inner.update(self, 1, k=2)",
    ];
    let mut expected: Vec<String> = once.iter().chain(&once).map(|s| s.to_string()).collect();
    expected.extend(
        [
            // Zero-argument `super()` uses the defining class, not the global.
            "registered ReplaceOptim",
            "global builtins.super",
            "call builtins.super(<class ReplaceOptim>, self)",
            "getattr super(<class ReplaceOptim>, self) __init__",
            "call super(<class ReplaceOptim>, self).__init__(priority=3)",
        ]
        .map(String::from),
    );
    assert_eq!(*host.0.lock().unwrap(), expected);
}

/// Object-E review §13: an explicit builtin call resolves the named
/// class's descriptor and checks its receiver.
#[test]
fn explicit_builtin_calls_check_the_named_descriptor() {
    let c = ctx();
    let l = Value::Shared(crate::object::list::new(vec![]).object());
    let dict_ = Base::Named("builtins", "dict");
    assert_eq!(
        error(base::call_on_class(
            &c,
            dict_,
            "append",
            vec![l.clone(), Value::int(1)],
            vec![]
        )),
        "type object 'dict' has no attribute 'append'"
    );
    assert_eq!(
        error(base::call_on_class(
            &c,
            dict_,
            "get",
            vec![l.clone(), Value::int(1)],
            vec![]
        )),
        "descriptor 'get' for 'dict' objects doesn't apply to a 'list' object"
    );
    assert_eq!(
        error(base::call_on_class(&c, dict_, "get", vec![], vec![])),
        "unbound method dict.get() needs an argument"
    );
    assert_eq!(
        error(base::call_on_class(
            &c,
            Base::Named("builtins", "object"),
            "__init__",
            vec![],
            vec![]
        )),
        "descriptor '__init__' of 'object' object needs an argument"
    );
    base::call_on_class(
        &c,
        Base::Named("builtins", "list"),
        "append",
        vec![l.clone(), Value::int(1)],
        vec![],
    )
    .unwrap();
    assert_eq!(l.py_repr().unwrap(), "[1]");
}

/// Object-E review §12: an imported class is read from the calling
/// module's global with a runtime, and resolves by its spec natively.
#[test]
fn imported_bases_read_the_call_sites_binding() {
    let host = Recorder::default();
    let c = Ctx::new(bela_core::Context::global(), &host);
    let this = foreign("self".into());
    base::call_on_class(
        &c,
        Base::Imported("sympy.derived", "Opt", &OPTIMIZATION),
        "__init__",
        vec![this],
        vec![],
    )
    .unwrap();
    assert_eq!(host.0.lock().unwrap()[0], "global sympy.derived.Opt");
    let native = ctx();
    let o = construct(
        &native,
        "sympy.codegen.rewriting.ReplaceOptim",
        &[Value::int(1), Value::int(2)],
        &[],
    );
    base::call_on_class(
        &native,
        Base::Imported("sympy.derived", "Opt", &OPTIMIZATION),
        "__init__",
        vec![o.clone(), Value::None, Value::int(9)],
        vec![],
    )
    .unwrap();
    assert_eq!(text(attr::get(&native, &o, "priority").unwrap()), "9");
}
