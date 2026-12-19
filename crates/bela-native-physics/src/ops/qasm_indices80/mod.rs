//! Capture the live helper before the labels getter, just as in Source.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
fn indices(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let helper = base::global_value(
        c,
        "sympy.physics.quantum.qasm",
        "get_indices",
        Value::Builtin("_qasm_targets80"),
    )?;
    let labels = attr::get(c, &a.value(0), "labels")?;
    let args = vec![a.value(1), labels];
    if matches!(helper, Value::Builtin("_qasm_targets80")) {
        let op = &super::qasm_targets80::GET_INDICES;
        return op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?);
    }
    base::construct(c, &helper, args, vec![])
}
pub static QASM_INDICES: Op = Op::method(
    "Qasm.indices",
    "sympy.physics.quantum.qasm.Qasm.indices",
    "Qasm",
    &[pos("self", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    indices,
)
.borrow_objects();
crate::register_ops! { QASM_INDICES }
