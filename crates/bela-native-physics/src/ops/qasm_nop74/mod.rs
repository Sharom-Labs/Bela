//! Source's actual no-op command; neither receiver nor arguments are inspected.
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};
fn nop(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Ok(Value::None)
}
pub static QASM_NOP: Op = Op::method(
    "Qasm.nop",
    "sympy.physics.quantum.qasm.Qasm.nop",
    "Qasm",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    nop,
)
.borrow_objects();
crate::register_ops! { QASM_NOP }
