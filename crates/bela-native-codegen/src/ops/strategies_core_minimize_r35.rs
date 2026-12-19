//! Minimize collects all rule results before the first objective evaluation.
use super::{strategies_core_rules_r35::local, strategies_core_switch_r35::global};
use crate::Value;
use crate::object::{iter, slot};
use crate::op::{Lit, Op, Ty, kwonly, pos, varargs};
const MODULE: &str = "sympy.strategies.core";

pub static IDENTITY: Op = Op::function(
    "_identity",
    "sympy.strategies.core._identity",
    &[pos("x", Ty::Any)],
    Ty::Any,
    |_, a| Ok(a.value(0)),
)
.borrow_objects();
pub static MINIMIZE: Op = Op::function(
    "strategies.minimize",
    "sympy.strategies.core.minimize",
    &[
        varargs("rules", Ty::Any),
        kwonly("objective", Ty::Any, Lit::Captured(MODULE, "_identity")),
    ],
    Ty::Any,
    |_, a| {
        Ok(local(
            &RULE,
            vec![a.value(1), Value::Tuple(a.varargs.clone())],
            &["objective", "rules"],
            "minrule",
            "minimize.<locals>.minrule",
        ))
    },
)
.borrow_objects()
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("minimize"),
});
pub static RULE: Op = Op::function(
    "_StrategiesCore.minrule",
    "sympy_bela._runtime.strategy_minrule",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let minimum = global(c, "min", Value::Builtin("min"))?;
        let captures = a.value(0);
        let rules = slot::get_item(c, &captures, &Value::int(1))?;
        let rules = iter::of(c, &rules)?;
        let mut results = vec![];
        while let Some(rule) = c.host.next_object(&rules)? {
            results.push(c.host.call_kw_preserving(&rule, vec![a.value(1)], vec![])?);
        }
        let objective = slot::get_item(c, &captures, &Value::int(0))?;
        c.host.call_kw_preserving(
            &minimum,
            vec![Value::List(results)],
            vec![("key".into(), objective)],
        )
    },
)
.borrow_objects();
crate::register_ops! { IDENTITY, MINIMIZE, RULE }
