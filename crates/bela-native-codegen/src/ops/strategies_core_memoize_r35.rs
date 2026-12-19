//! A memoized rule retains one authoritative cache and only writes after success.
use super::strategies_core_rules_r35::local;
use crate::Value;
use crate::object::{dict, slot};
use crate::op::{BindPolicy, Op, Ty, pos};

pub static MEMOIZE: Op = Op::function(
    "strategies.memoize",
    "sympy.strategies.core.memoize",
    &[pos("rule", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local(
            &RULE,
            vec![
                Value::Shared(dict::new(dict::Flavor::Dict).object()),
                a.value(0),
            ],
            &["cache", "rule"],
            "memoized_rl",
            "memoize.<locals>.memoized_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("memoize"),
});

pub static RULE: Op = Op::function(
    "_StrategiesCore.memoized_rl",
    "sympy_bela._runtime.strategy_memoized_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = a.value(0);
        let expr = a.value(1);
        let cache = slot::get_item(c, &captures, &Value::int(0))?;
        if slot::contains(c, &cache, &expr)? {
            return slot::get_item(c, &slot::get_item(c, &captures, &Value::int(0))?, &expr);
        }
        let rule = slot::get_item(c, &captures, &Value::int(1))?;
        let result = c
            .host
            .call_kw_preserving(&rule, vec![expr.clone()], vec![])?;
        slot::set_item(
            c,
            &slot::get_item(c, &captures, &Value::int(0))?,
            expr,
            result.clone(),
        )?;
        Ok(result)
    },
)
.borrow_objects();
crate::register_ops! { MEMOIZE, RULE }
