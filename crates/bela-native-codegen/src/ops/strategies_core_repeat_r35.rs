//! First-changing and fixed-point strategies retain actual comparison protocols.
use super::strategies_core_rules_r35::local;
use crate::object::{iter, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Result, Value};

pub static DO_ONE: Op = Op::function(
    "strategies.do_one",
    "sympy.strategies.core.do_one",
    &[varargs("rules", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local(
            &DO_ONE_RULE,
            vec![Value::Tuple(a.varargs.clone())],
            &["rules"],
            "do_one_rl",
            "do_one.<locals>.do_one_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("do_one"),
});
pub static EXHAUST: Op = Op::function(
    "strategies.exhaust",
    "sympy.strategies.core.exhaust",
    &[pos("rule", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local(
            &EXHAUST_RULE,
            vec![a.value(0)],
            &["rule"],
            "exhaustive_rl",
            "exhaust.<locals>.exhaustive_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("exhaust"),
});
fn different(c: &crate::Ctx<'_>, new: &Value, old: &Value) -> Result<bool> {
    let comparison = c.host.rich_compare("!=", new, old)?;
    c.truthy(&comparison)
}
pub static DO_ONE_RULE: Op = Op::function(
    "_StrategiesCore.do_one_rl",
    "sympy_bela._runtime.strategy_do_one_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let rules = slot::get_item(c, &a.value(0), &Value::int(0))?;
        let rules = iter::of(c, &rules)?;
        let expr = a.value(1);
        while let Some(rule) = c.host.next_object(&rules)? {
            let result = c
                .host
                .call_kw_preserving(&rule, vec![expr.clone()], vec![])?;
            if different(c, &result, &expr)? {
                return Ok(result);
            }
        }
        Ok(expr)
    },
)
.borrow_objects();
pub static EXHAUST_RULE: Op = Op::function(
    "_StrategiesCore.exhaustive_rl",
    "sympy_bela._runtime.strategy_exhaustive_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let rule = slot::get_item(c, &a.value(0), &Value::int(0))?;
        let mut old = a.value(1);
        let mut new = c
            .host
            .call_kw_preserving(&rule, vec![old.clone()], vec![])?;
        while different(c, &new, &old)? {
            let next = c
                .host
                .call_kw_preserving(&rule, vec![new.clone()], vec![])?;
            old = new;
            new = next;
        }
        Ok(new)
    },
)
.borrow_objects();
crate::register_ops! { DO_ONE, EXHAUST, DO_ONE_RULE, EXHAUST_RULE }
