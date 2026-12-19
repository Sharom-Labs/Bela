//! T1 named-type validation, shared with the typed equation view.
use crate::Value;
use crate::op::{Op, Ty, pos};
use bela_solvers::diophantine::DiopType;

pub static TYPE: Op = Op::function(
    "slim_t1_diop_type",
    "sympy_bela._runtime.slim_t1_diop_type",
    &[pos("name", Ty::Str)],
    Ty::Str,
    |c, a| {
        Ok(Value::str(
            DiopType::require_name(&c.string(&a.value(0), "name")?)?.name(),
        ))
    },
);
crate::register_ops! { TYPE }
