//! Capture the live index helper before reading the receiver's labels.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
fn index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let helper = base::global_value(
        c,
        "sympy.physics.quantum.qasm",
        "get_index",
        Value::Builtin("_qasm_getindex79"),
    )?;
    let labels = attr::get(c, &a.value(0), "labels")?;
    let args = vec![a.value(1), labels];
    if matches!(helper, Value::Builtin("_qasm_getindex79")) {
        let op = &super::qasm_getindex79::GET_INDEX;
        return op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?);
    }
    base::construct(c, &helper, args, vec![])
}
pub static QASM_INDEX: Op = Op::method(
    "Qasm.index",
    "sympy.physics.quantum.qasm.Qasm.index",
    "Qasm",
    &[pos("self", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    index,
)
.borrow_objects();
crate::register_ops! { QASM_INDEX }
