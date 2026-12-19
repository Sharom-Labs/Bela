//! Python compatibility dialect: callback debugging and runtime output protocols.
use super::{strategies_core_rules_r35::local, strategies_core_switch_r35::global};
use crate::Value;
use crate::object::{attr, compare, slot};
use crate::op::{BindPolicy, Lit, Op, Ty, opt, pos, posonly, varargs, varkw};

pub static DEBUG: Op = Op::function(
    "strategies.debug",
    "sympy.strategies.core.debug",
    &[pos("rule", Ty::Any), opt("file", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| {
        let file = a.value(1);
        let file = if c.host.same_object(&file, &Value::None) {
            global(c, "stdout", Value::None)?
        } else {
            file
        };
        Ok(local(
            &RULE,
            vec![file, a.value(0)],
            &["file", "rule"],
            "debug_rl",
            "debug.<locals>.debug_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("debug"),
});
pub static RULE: Op = Op::function(
    "_StrategiesCore.debug_rl",
    "sympy_bela._runtime.strategy_debug_rl",
    &[
        posonly("_captures", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let captures = a.value(0);
        let expr = slot::get_item(c, &Value::Tuple(a.varargs.clone()), &Value::int(0))?;
        let rule = slot::get_item(c, &captures, &Value::int(1))?;
        let result = c
            .host
            .call_kw_preserving(&rule, a.varargs.clone(), a.varkw.clone())?;
        if c.host
            .truthy(&compare::rich_not_equal(c, &result, &expr)?)?
        {
            let file = slot::get_item(c, &captures, &Value::int(0))?;
            attr::call_lazy(c, &file, "write", || {
                let name = attr::get(c, &rule, "__name__")?;
                let text = c.host.call_method_preserving(
                    &Value::str("Rule: %s\n"),
                    "__mod__",
                    vec![name],
                    vec![],
                )?;
                Ok(vec![text])
            })?;
            let file = slot::get_item(c, &captures, &Value::int(0))?;
            attr::call_lazy(c, &file, "write", || {
                let text = c.host.call_method_preserving(
                    &Value::str("In:   %s\nOut:  %s\n\n"),
                    "__mod__",
                    vec![Value::Tuple(vec![expr.clone(), result.clone()])],
                    vec![],
                )?;
                Ok(vec![text])
            })?;
        }
        Ok(result)
    },
)
.borrow_objects();
crate::register_ops! { DEBUG, RULE }
