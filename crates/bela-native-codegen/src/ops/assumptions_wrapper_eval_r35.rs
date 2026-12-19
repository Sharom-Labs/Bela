//! Assumption-property methods retain a live fact cell and wrapper globals.
use super::{strategies_core_rules_r35::local_in, strategies_core_switch_r35::global_in};
use crate::Value;
use crate::object::{attr, callable::closure_value};
use crate::op::{BindPolicy, Op, Ty, pos};

const MODULE: &str = "sympy.assumptions.wrapper";
pub static MAKE_EVAL_METHOD: Op = Op::function(
    "assumptions.make_eval_method",
    "sympy.assumptions.wrapper.make_eval_method",
    &[pos("fact", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local_in(
            MODULE,
            &GETIT,
            vec![a.value(0)],
            &["fact"],
            "getit",
            "make_eval_method.<locals>.getit",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("make_eval_method"),
});

pub static GETIT: Op = Op::function(
    "_AssumptionsWrapper.getit",
    "sympy_bela._runtime.assumptions_wrapper_getit",
    &[pos("_captures", Ty::Any), pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let getattr = global_in(c, MODULE, "getattr", Value::Builtin("getattr"))?;
        let q = global_in(c, MODULE, "Q", Value::None)?;
        let fact = closure_value(c, &a.value(0), 0, "fact")?;
        let pred = c.host.call_kw_preserving(&getattr, vec![q, fact], vec![])?;
        drop(getattr);
        // LOAD_GLOBAL ask precedes evaluating pred(self.expr).
        let ask = global_in(c, MODULE, "ask", Value::Builtin("ask"))?;
        let expr = attr::get(c, &a.value(1), "expr")?;
        let proposition = c.host.call_kw_preserving(&pred, vec![expr], vec![])?;
        let assumptions = attr::get(c, &a.value(1), "assumptions")?;
        c.host
            .call_kw_preserving(&ask, vec![proposition, assumptions], vec![])
    },
)
.borrow_objects()
.cell_captures();
crate::register_ops! { MAKE_EVAL_METHOD, GETIT }
