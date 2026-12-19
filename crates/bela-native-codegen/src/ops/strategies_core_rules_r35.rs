//! Portable lexical strategy rules, with caller-owned callbacks retained intact.
use crate::object::{callable, iter, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};

const MODULE: &str = "sympy.strategies.core";
pub(super) fn local(
    op: &'static Op,
    captures: Vec<Value>,
    names: &'static [&'static str],
    name: &'static str,
    qualname: &'static str,
) -> Value {
    local_in(MODULE, op, captures, names, name, qualname)
}
pub(super) fn local_in(
    module: &'static str,
    op: &'static Op,
    captures: Vec<Value>,
    names: &'static [&'static str],
    name: &'static str,
    qualname: &'static str,
) -> Value {
    callable::function(callable::Function {
        op,
        captures: Value::Tuple(captures),
        capture_names: names,
        defaults: vec![],
        name,
        qualname,
        module,
    })
}
pub static NULL_SAFE: Op = Op::function(
    "strategies.null_safe",
    "sympy.strategies.core.null_safe",
    &[pos("rule", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local(
            &NULL_RULE,
            vec![a.value(0)],
            &["rule"],
            "null_safe_rl",
            "null_safe.<locals>.null_safe_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("null_safe"),
});
pub static CONDITION: Op = Op::function(
    "strategies.condition",
    "sympy.strategies.core.condition",
    &[pos("cond", Ty::Any), pos("rule", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local(
            &CONDITION_RULE,
            vec![a.value(0), a.value(1)],
            &["cond", "rule"],
            "conditioned_rl",
            "condition.<locals>.conditioned_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("condition"),
});
pub static CHAIN: Op = Op::function(
    "strategies.chain",
    "sympy.strategies.core.chain",
    &[varargs("rules", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local(
            &CHAIN_RULE,
            vec![Value::Tuple(a.varargs.clone())],
            &["rules"],
            "chain_rl",
            "chain.<locals>.chain_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("chain"),
});
fn capture(c: &Ctx<'_>, a: &Args, index: i64) -> Result<Value> {
    slot::get_item(c, &a.value(0), &Value::int(index))
}
pub static NULL_RULE: Op = Op::function(
    "_StrategiesCore.null_safe_rl",
    "sympy_bela._runtime.strategy_null_safe_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let expr = a.value(1);
        let result = c
            .host
            .call_kw_preserving(&capture(c, a, 0)?, vec![expr.clone()], vec![])?;
        Ok(if c.host.same_object(&result, &Value::None) {
            expr
        } else {
            result
        })
    },
)
.borrow_objects();
pub static CONDITION_RULE: Op = Op::function(
    "_StrategiesCore.conditioned_rl",
    "sympy_bela._runtime.strategy_conditioned_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let expr = a.value(1);
        let condition =
            c.host
                .call_kw_preserving(&capture(c, a, 0)?, vec![expr.clone()], vec![])?;
        if c.truthy(&condition)? {
            c.host
                .call_kw_preserving(&capture(c, a, 1)?, vec![expr], vec![])
        } else {
            Ok(expr)
        }
    },
)
.borrow_objects();
pub static CHAIN_RULE: Op = Op::function(
    "_StrategiesCore.chain_rl",
    "sympy_bela._runtime.strategy_chain_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let rules = iter::of(c, &capture(c, a, 0)?)?;
        let mut expr = a.value(1);
        while let Some(rule) = c.host.next_object(&rules)? {
            expr = c.host.call_kw_preserving(&rule, vec![expr], vec![])?;
        }
        Ok(expr)
    },
)
.borrow_objects();
crate::register_ops! { NULL_SAFE, CONDITION, CHAIN, NULL_RULE, CONDITION_RULE, CHAIN_RULE }
