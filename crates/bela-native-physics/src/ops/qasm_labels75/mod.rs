//! Copy reversed labels through existing iterator/list primitives and live globals.
use crate::object::{attr, base, init, iter, list};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
const HOME: &str = "sympy.physics.quantum.qasm";
fn labels(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let list_fn = base::global_value(c, HOME, "list", Value::Builtin("_qasm_list75"))?;
    let reverse_fn = base::global_value(c, HOME, "reversed", Value::Builtin("_qasm_reversed75"))?;
    let input = attr::get(c, &a.value(0), "labels")?;
    let reverse = if matches!(reverse_fn, Value::Builtin("_qasm_reversed75")) {
        iter::reversed(c, &input)?
    } else {
        base::construct(c, &reverse_fn, vec![input], vec![])?
    };
    if matches!(list_fn, Value::Builtin("_qasm_list75")) {
        let state = list::new(Vec::new());
        init::list_init(c, &state, &[reverse], &[])?;
        return Ok(Value::Shared(state.object()));
    }
    base::construct(c, &list_fn, vec![reverse], vec![])
}
pub static QASM_GET_LABELS: Op = Op::method(
    "Qasm.get_labels",
    "sympy.physics.quantum.qasm.Qasm.get_labels",
    "Qasm",
    &[pos("self", Ty::Any)],
    Ty::Any,
    labels,
)
.borrow_objects();
crate::register_ops! { QASM_GET_LABELS }
