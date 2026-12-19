//! Python-dialect catch labels are checked only after a callback raises.
use super::strategies_core_rules_r35::local;
use crate::object::callable::closure_value;
use crate::op::{Op, Ty, pos};

pub static TRYIT: Op = Op::function(
    "strategies.tryit",
    "sympy.strategies.core.tryit",
    &[pos("rule", Ty::Any), pos("exception", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local(
            &RULE,
            vec![a.value(1), a.value(0)],
            &["exception", "rule"],
            "try_rl",
            "tryit.<locals>.try_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: Some("tryit"),
});
pub static RULE: Op = Op::function(
    "_StrategiesCore.try_rl",
    "sympy_bela._runtime.strategy_try_rl",
    &[pos("_captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = a.value(0);
        let expr = a.value(1);
        let result = (|| {
            let rule = closure_value(c, &captures, 1, "rule")?;
            c.host.call_kw_preserving(&rule, vec![expr.clone()], vec![])
        })();
        match result {
            Ok(value) => Ok(value),
            Err(original) => {
                let matched = (|| {
                    let labels = closure_value(c, &captures, 0, "exception")?;
                    c.host.exception_matches(&original, &labels)
                })();
                match matched {
                    Ok(true) => Ok(expr),
                    Ok(false) => Err(original),
                    Err(error) => Err(crate::error::with_context(error, original)),
                }
            }
        }
    },
)
.borrow_objects()
.cell_captures();
crate::register_ops! { TRYIT, RULE }
