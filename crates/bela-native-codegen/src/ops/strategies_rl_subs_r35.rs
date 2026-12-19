//! Exact one-node replacement preserves runtime equality and opaque owners.
use super::strategies_core_rules_r35::local_in;
use crate::Value;
use crate::object::{compare, slot};
use crate::op::{BindPolicy, Op, Ty, pos};

pub static SUBS: Op = Op::function(
    "rl.subs",
    "sympy.strategies.rl.subs",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local_in(
            "sympy.strategies.rl",
            &RULE,
            vec![a.value(0), a.value(1)],
            &["a", "b"],
            "subs_rl",
            "subs.<locals>.subs_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("subs"),
});
pub static RULE: Op = Op::function(
    "_StrategiesRl.subs_rl",
    "sympy_bela._runtime.strategy_subs_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = a.value(0);
        let expr = a.value(1);
        let target = slot::get_item(c, &captures, &Value::int(0))?;
        let equal = compare::rich_equal(c, &expr, &target)?;
        if c.host.truthy(&equal)? {
            slot::get_item(c, &captures, &Value::int(1))
        } else {
            Ok(expr)
        }
    },
)
.borrow_objects();
crate::register_ops! { SUBS, RULE }
