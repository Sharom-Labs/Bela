//! Array adjoints follow live evaluation, transpose and conjugation hooks.
use super::slim_te1_protocol::call_table;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static ADJOINT: Op = Op::method(
    "NDimArray.adjoint",
    "sympy.tensor.array.ndim_array.NDimArray.adjoint",
    "NDimArray",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| attr::call(c, &a.value(0), "_eval_adjoint", vec![]),
)
.borrow_objects();

pub static EVAL: Op = Op::method(
    "NDimArray._eval_adjoint",
    "sympy.tensor.array.ndim_array.NDimArray._eval_adjoint",
    "NDimArray",
    &[pos("self", Ty::Any)],
    Ty::Any,
    evaluate,
)
.borrow_objects();
pub static CONJUGATE: Op = Op::method(
    "NDimArray.conjugate",
    "sympy.tensor.array.ndim_array.NDimArray.conjugate",
    "NDimArray",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| attr::call(c, &a.value(0), "_eval_conjugate", vec![]),
)
.borrow_objects();

pub static EVAL_CONJUGATE: Op = Op::method(
    "NDimArray._eval_conjugate",
    "sympy.tensor.array.ndim_array.NDimArray._eval_conjugate",
    "NDimArray",
    &[pos("self", Ty::Any)],
    Ty::Any,
    conjugate,
)
.borrow_objects();
crate::register_ops! { ADJOINT, EVAL, CONJUGATE, EVAL_CONJUGATE }

fn evaluate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if c.host.exports_containers() {
        let transposed = attr::call(c, &a.value(0), "transpose", vec![])?;
        return attr::call(c, &transposed, "conjugate", vec![]);
    }
    let transposed = call_table(c, "NDimArray.transpose", vec![a.value(0)], vec![])?;
    call_table(c, "NDimArray.conjugate", vec![transposed], vec![])
}

fn conjugate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    if c.host.exports_containers() {
        // The local import is retained before evaluating the constructor.
        let flatten = base::global_value(c, "sympy.tensor.array.arrayop", "Flatten", Value::None)?;
        let constructor = if super::arrays::array_of(c, &object)?
            .snapshot
            .class
            .mutable()
        {
            // Mutable arrays are not Basic and have no `func` property.
            c.host.class_of(&object)?
        } else {
            attr::get(c, &object, "func")?
        };
        let flattened = c.host.call_object(&flatten, vec![object.clone()])?;
        let iterator = c.host.iterator(&flattened)?;
        let mut values = vec![];
        while let Some(value) = c.host.iter_next_object(&iterator)? {
            values.push(attr::call(c, &value, "conjugate", vec![])?);
        }
        let shape = attr::get(c, &object, "shape")?;
        return c
            .host
            .call_object(&constructor, vec![Value::List(values), shape]);
    }
    let array = super::arrays::array_of(c, &object)?;
    // The source passes a concrete list to its constructor, not the lazy
    // map used by applyfunc (which has different rank-zero boundary errors).
    let mut result = array.materialize(c)?;
    use bela_tensor::array::Storage;
    result.storage = match result.storage {
        Storage::Dense(values) => Storage::Dense(
            values
                .iter()
                .map(|value| c.core.conjugate_(value))
                .collect(),
        ),
        Storage::Sparse(values) => Storage::Sparse(
            values
                .into_iter()
                .map(|(index, value)| (index, c.core.conjugate_(&value)))
                .filter(|(_, value)| !value.is_zero())
                .collect(),
        ),
    };
    super::arrays::methods::output(c, result, array.snapshot.class, None)
}
