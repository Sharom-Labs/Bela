//! Preserve the two independent scalar-flattening tests and live backend protocols.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
const HOME: &str = "sympy.physics.quantum.matrixutils";
fn one(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let shape = attr::get(c, value, "shape")?;
    c.truthy(&c.host.rich_compare(
        "==",
        &shape,
        &Value::Tuple(vec![Value::int(1), Value::int(1)]),
    )?)
}
fn flatten(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut value = a.value(0);
    let class = base::global_value(c, HOME, "MatrixBase", Value::Class("MatrixBase".into()))?;
    let matrix = if !c.host.exports_containers()
        && matches!(&class, Value::Class(name) if name.as_ref() == "MatrixBase")
    {
        c.host.matrix(&value).ok()
    } else {
        None
    };
    if let Some(matrix) = matrix {
        if matrix.rows == 1 && matrix.cols == 1 {
            value = Value::Expr(matrix.get(0, 0).clone());
        }
    } else if c.host.instance_of(&value, &class)? && one(c, &value)? {
        value = c.host.item_object(c, &value, &Value::int(0))?;
    }
    let numpy = base::global_value(
        c,
        HOME,
        "numpy_ndarray",
        Value::Class("numpy.ndarray".into()),
    )?;
    let scipy = base::global_value(
        c,
        HOME,
        "scipy_sparse_matrix",
        Value::Class("scipy.sparse.spmatrix".into()),
    )?;
    if (c.host.instance_of(&value, &numpy)? || c.host.instance_of(&value, &scipy)?)
        && one(c, &value)?
    {
        let complex = base::global_value(c, HOME, "complex", Value::Builtin("complex"))?;
        let scalar =
            c.host
                .item_object(c, &value, &Value::Tuple(vec![Value::int(0), Value::int(0)]))?;
        value = base::construct(c, &complex, vec![scalar], vec![])?;
    }
    Ok(value)
}
pub static FLATTEN_SCALAR: Op = Op::function(
    "flatten_scalar",
    "sympy.physics.quantum.matrixutils.flatten_scalar",
    &[pos("e", Ty::Any)],
    Ty::Any,
    flatten,
)
.borrow_objects();
crate::register_ops! { FLATTEN_SCALAR }
