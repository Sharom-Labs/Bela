//! Sorting strategies retain a live key cell and a definition-time constructor.
use super::{strategies_core_rules_r35::local_in, strategies_core_switch_r35::global_in};
use crate::Value;
use crate::object::{attr, base, callable::closure_value};
use crate::op::{BindPolicy, Lit, Op, Ty, opt, pos};

const MODULE: &str = "sympy.strategies.rl";
pub static SORT: Op = Op::function(
    "rl.sort",
    "sympy.strategies.rl.sort",
    &[
        pos("key", Ty::Any),
        opt("new", Ty::Any, Lit::Captured(MODULE, "new")),
    ],
    Ty::Any,
    |_, a| {
        Ok(local_in(
            MODULE,
            &RULE,
            vec![a.value(0), a.value(1)],
            &["key", "new"],
            "sort_rl",
            "sort.<locals>.sort_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("sort"),
});

pub static RULE: Op = Op::function(
    "_StrategiesRL.sort_rl",
    "sympy_bela._runtime.strategy_sort_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = a.value(0);
        let expr = a.value(1);
        // CALL_FUNCTION_EX retains the constructor before reading the class,
        // sorted global, operands or key. Any of those may mutate its cell.
        let constructor = closure_value(c, &captures, 1, "new")?;
        let class = attr::get(c, &expr, "__class__")?;
        let sorted = global_in(c, MODULE, "sorted", Value::Builtin("sorted"))?;
        let args = attr::get(c, &expr, "args")?;
        let key = closure_value(c, &captures, 0, "key")?;
        let ordered = c
            .host
            .call_kw_preserving(&sorted, vec![args], vec![("key".into(), key)])?;
        if let Some(result) = c.host.call_expanded(
            &constructor,
            vec![class.clone()],
            &ordered,
            &Value::Dict(vec![]),
        )? {
            return Ok(result);
        }
        let mut arguments = vec![class];
        arguments.extend(base::star_items(c, &constructor, &ordered)?);
        c.host.call_kw_preserving(&constructor, arguments, vec![])
    },
)
.borrow_objects()
.cell_captures();
crate::register_ops! { SORT, RULE }
