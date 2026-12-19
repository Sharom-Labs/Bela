use super::*;
use crate::{Host, Op, Ty, op::pos};
struct Caller;
impl Host for Caller {
    fn call(&self, function: &Value, arguments: Vec<Value>) -> Result<Value> {
        assert!(matches!(function, Value::Str(name) if &**name == "caller callback"));
        assert!(arguments.is_empty());
        Ok(Value::Bool(true))
    }
}
static BODY: Op = Op::function(
    "context_callback_probe",
    "sympy_bela._probes.context_callback_probe",
    &[pos("target", Ty::Any)],
    Ty::Any,
    |c, a| c.host.call(&a.value(0), vec![]),
);
static KEY_BODY: Op = Op::function(
    "context_key_probe",
    "sympy_bela._probes.context_key_probe",
    &[pos("target", Ty::Any), pos("item", Ty::Any)],
    Ty::Any,
    |c, a| {
        c.host.call(&a.value(0), vec![])?;
        Ok(a.value(1))
    },
);
#[test]
fn sorting_retained_keys_keeps_the_original_host() {
    let c = Ctx::new(bela_core::Context::global(), &Caller);
    let key = super::super::callable::function(super::super::callable::Function {
        op: &KEY_BODY,
        captures: Value::str("caller callback"),
        capture_names: &["target"],
        defaults: vec![],
        name: "probe",
        qualname: "probe",
        module: "sympy_bela._probes",
    });
    let result = super::super::sort::sorted(
        &c,
        &Value::List(vec![Value::int(2), Value::int(1)]),
        Some(key),
        None,
    )
    .unwrap();
    let items = super::super::list::items(&super::super::list::of(&result).unwrap()).unwrap();
    assert!(crate::native_eq(&items[0], &Value::int(1)));
    assert!(crate::native_eq(&items[1], &Value::int(2)));
}
#[test]
fn retained_function_construction_keeps_the_original_host() {
    let caller = Caller;
    let c = Ctx::new(bela_core::Context::global(), &caller);
    let function = super::super::callable::function(super::super::callable::Function {
        op: &BODY,
        captures: Value::str("caller callback"),
        capture_names: &["target"],
        defaults: vec![],
        name: "probe",
        qualname: "probe",
        module: "sympy_bela._probes",
    });
    assert!(matches!(
        construct(&c, &function, vec![], vec![]).unwrap(),
        Value::Bool(true)
    ));
}
