use super::*;
static BODY: Op = Op::function(
    "function_metadata_probe",
    "sympy_bela._probes.function_metadata_probe",
    &[],
    crate::Ty::Any,
    |_, _| Ok(Value::None),
);
#[test]
fn only_explicit_cache_owners_retain_a_projection() {
    for (constructor, cached) in [
        (function as fn(Function) -> Value, false),
        (cached_function as fn(Function) -> Value, true),
    ] {
        let value = constructor(Function {
            op: &BODY,
            captures: Value::Tuple(vec![]),
            capture_names: &[],
            defaults: vec![],
            name: "probe",
            qualname: "probe",
            module: "sympy_bela._probes",
        });
        assert!(is_function(&value));
        assert_eq!(function_of(&value).unwrap().name, "probe");
        let projection = crate::object::list::new(vec![]).object();
        let weak = projection.downgrade();
        retain_projection(&value, Value::Shared(projection));
        assert_eq!(weak.is_alive(), cached);
        assert_eq!(retained_projection(&value).is_some(), cached);
        drop(value);
        assert!(!weak.is_alive());
    }
}

#[test]
fn native_closure_calls_keep_the_callers_host() {
    use crate::Host;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct CallbackHost(AtomicUsize);
    impl Host for CallbackHost {
        fn call(&self, function: &Value, args: Vec<Value>) -> Result<Value> {
            assert!(matches!(function, Value::Builtin("host-only-callback")));
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(args[0].clone())
        }
    }
    static RELAY: Op = Op::function(
        "closure_host_probe",
        "sympy_bela._probes.closure_host_probe",
        &[
            crate::op::pos("_captures", crate::Ty::Any),
            crate::op::pos("expr", crate::Ty::Any),
        ],
        crate::Ty::Any,
        |c, a| {
            let callback = super::super::slot::get_item(c, &a.value(0), &Value::int(0))?;
            c.host
                .call_kw_preserving(&callback, vec![a.value(1)], vec![])
        },
    )
    .borrow_objects();
    let host = CallbackHost(AtomicUsize::new(0));
    let closure = function(Function {
        op: &RELAY,
        captures: Value::Tuple(vec![Value::Builtin("host-only-callback")]),
        capture_names: &["callback"],
        defaults: vec![],
        name: "relay",
        qualname: "probe.<locals>.relay",
        module: "sympy_bela._probes",
    });
    let result = host
        .call_kw_preserving(&closure, vec![Value::Bool(true)], vec![])
        .unwrap();
    assert!(matches!(result, Value::Bool(true)));
    let result = host
        .call_object(&closure, vec![Value::Bool(false)])
        .unwrap();
    assert!(matches!(result, Value::Bool(false)));
    assert_eq!(host.0.load(Ordering::Relaxed), 2);
}

#[test]
fn native_function_names_match_their_export_metadata() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let value = function(Function {
        op: &BODY,
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "probe",
        qualname: "Owner.method.<locals>.probe",
        module: "sympy_bela._probes",
    });
    for (name, expected) in [
        ("__name__", "probe"),
        ("__qualname__", "Owner.method.<locals>.probe"),
        ("__module__", "sympy_bela._probes"),
    ] {
        assert!(crate::native_eq(
            &super::super::attr::get(&c, &value, name).unwrap(),
            &Value::str(expected)
        ));
    }
}
