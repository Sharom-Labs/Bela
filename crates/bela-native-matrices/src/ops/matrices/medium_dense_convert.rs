//! Dense matrix conversions retain the source's live Matrix constructor.
use crate::object::base;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static DENSEMATRIX_AS_MUTABLE: Op = Op::method(
    "DenseMatrix.as_mutable",
    "sympy.matrices.dense.DenseMatrix.as_mutable",
    "DenseMatrix",
    &[pos("self", Ty::Any)],
    Ty::Any,
    as_mutable,
)
.borrow_objects();
crate::register_ops! { DENSEMATRIX_AS_MUTABLE, }

fn as_mutable(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = base::global_value(
        c,
        "sympy.matrices.dense",
        "Matrix",
        Value::Class("MutableDenseMatrix".into()),
    )?;
    if !c.host.exports_containers()
        && matches!(&constructor, Value::Class(name) if name.as_ref() == "MutableDenseMatrix")
    {
        // The C matrix constructor's owned mutable storage is a fresh value,
        // never a relabelled immutable expression or an alias of the input.
        let op = crate::ops::find("_mutable_matrix").expect("mutable matrix transport");
        return op.run(
            c,
            &crate::bind(op, vec![a.value(0)], std::iter::empty::<(&str, Value)>())?,
        );
    }
    base::construct(c, &constructor, vec![a.value(0)], vec![])
}
