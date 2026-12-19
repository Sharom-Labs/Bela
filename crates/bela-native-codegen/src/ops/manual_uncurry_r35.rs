//! Manual integration's uncurry adapter is a cell-backed runtime call protocol.
use super::strategies_core_rules_r35::local_in;
use crate::object::{base, callable::closure_value};
use crate::op::{BindPolicy, Op, Ty, pos};
use crate::{Ctx, Result, Value};

const MODULE: &str = "sympy.integrals.manualintegrate";
pub static UNCURRY: Op = Op::function(
    "manualintegrate.uncurry",
    "sympy.integrals.manualintegrate.uncurry",
    &[pos("func", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local_in(
            MODULE,
            &RULE,
            vec![a.value(0)],
            &["func"],
            "uncurry_rl",
            "uncurry.<locals>.uncurry_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("uncurry"),
});

pub static RULE: Op = Op::function(
    "_ManualIntegration.uncurry_rl",
    "sympy_bela._runtime.manual_uncurry_rl",
    &[pos("_captures", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let func = closure_value(c, &a.value(0), 0, "func")?;
        let args = a.value(1);
        apply(c, &func, &args)
    },
)
.borrow_objects()
.cell_captures();
crate::register_ops! { UNCURRY, RULE }

pub(super) fn apply(c: &Ctx<'_>, func: &Value, args: &Value) -> Result<Value> {
    if let Some(result) = c
        .host
        .call_expanded(func, vec![], args, &Value::Dict(vec![]))?
    {
        return Ok(result);
    }
    base::call_star(c, func, args, vec![])
}
