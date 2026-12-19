//! Source's list comprehension: iterate lazily and resolve get_index per item.
use crate::object::{base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
fn indices(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let iterator = iter::of(c, &a.value(0))?;
    let labels = a.value(1);
    let mut result = Vec::new();
    while let Some(target) = crate::with_iter_host(c.host, || c.host.next_item(&iterator))? {
        let helper = base::global_value(
            c,
            "sympy.physics.quantum.qasm",
            "get_index",
            Value::Builtin("_qasm_getindex80"),
        )?;
        let args = vec![target, labels.clone()];
        let value = if matches!(helper, Value::Builtin("_qasm_getindex80")) {
            let op = &super::qasm_getindex79::GET_INDEX;
            op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)?
        } else {
            base::construct(c, &helper, args, vec![])?
        };
        result.push(value);
    }
    Ok(Value::List(result))
}
pub static GET_INDICES: Op = Op::function(
    "qasm.get_indices",
    "sympy.physics.quantum.qasm.get_indices",
    &[pos("targets", Ty::Any), pos("labels", Ty::Any)],
    Ty::Any,
    indices,
)
.borrow_objects();
crate::register_ops! { GET_INDICES }
