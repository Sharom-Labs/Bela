//! Typed strategies use the live tools globals, then the shared switch factory.
use super::strategies_core_switch_r35::global_in;
use crate::Value;
use crate::op::{BindPolicy, Op, Ty, pos};

pub static TYPED: Op = Op::function(
    "strategies.typed",
    "sympy.strategies.tools.typed",
    &[pos("ruletypes", Ty::Any)],
    Ty::Any,
    |c, a| {
        let switch = global_in(
            c,
            "sympy.strategies.tools",
            "switch",
            Value::Builtin("strategies.switch"),
        )?;
        // The existing class probe implements type(obj) for retained C owners
        // as well as wire containers and mathematical leaves.
        let key = global_in(
            c,
            "sympy.strategies.tools",
            "type",
            Value::Builtin("_obj_class"),
        )?;
        c.host
            .call_kw_preserving(&switch, vec![key, a.value(0)], vec![])
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("typed"),
});
crate::register_ops! { TYPED }
