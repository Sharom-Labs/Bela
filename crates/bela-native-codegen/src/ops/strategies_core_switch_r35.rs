//! Select a live mapping rule using source attribute/global evaluation order.
use super::strategies_core_rules_r35::local;
use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
const MODULE: &str = "sympy.strategies.core";

pub static SWITCH: Op = Op::function(
    "strategies.switch",
    "sympy.strategies.core.switch",
    &[pos("key", Ty::Any), pos("ruledict", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local(
            &RULE,
            vec![a.value(0), a.value(1)],
            &["key", "ruledict"],
            "switch_rl",
            "switch.<locals>.switch_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("switch"),
});
pub(super) fn global(c: &Ctx<'_>, name: &str, native: Value) -> Result<Value> {
    global_in(c, MODULE, name, native)
}
pub(super) fn global_in(c: &Ctx<'_>, module: &str, name: &str, native: Value) -> Result<Value> {
    match c.host.module_namespace_value(module, name, native.clone()) {
        Ok(value) => Ok(value),
        Err(error)
            if c.host
                .exception_matches(&error, &Value::Class("builtins.NameError".into()))? =>
        {
            c.host.module_namespace_value("builtins", name, native)
        }
        Err(error) => Err(error),
    }
}
pub static RULE: Op = Op::function(
    "_StrategiesCore.switch_rl",
    "sympy_bela._runtime.strategy_switch_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = a.value(0);
        let key = slot::get_item(c, &captures, &Value::int(0))?;
        let ruledict = slot::get_item(c, &captures, &Value::int(1))?;
        let expr = a.value(1);
        let rule = attr::call_lazy(c, &ruledict, "get", || {
            let selected = c
                .host
                .call_kw_preserving(&key, vec![expr.clone()], vec![])?;
            Ok(vec![
                selected,
                global(c, "identity", Value::Builtin("strategies.identity"))?,
            ])
        })?;
        c.host.call_kw_preserving(&rule, vec![expr], vec![])
    },
)
.borrow_objects();
crate::register_ops! { SWITCH, RULE }
