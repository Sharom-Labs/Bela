//! Hermitian transpose over the existing explicit-matrix and runtime protocols.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
const HOME: &str = "sympy.physics.quantum.matrixutils";
fn dagger(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let matrix = base::global_value(c, HOME, "MatrixBase", Value::Class("MatrixBase".into()))?;
    let native_matrix = !c.host.exports_containers()
        && matches!(&matrix, Value::Class(name) if name.as_ref() == "MatrixBase")
        && c.host.matrix(&value).is_ok();
    if native_matrix {
        let op = crate::find("MatrixBase.adjoint").expect("registered N17 operation");
        return op.run(
            c,
            &crate::bind::bind(op, vec![value], Vec::<(String, Value)>::new())?,
        );
    }
    if c.host.instance_of(&value, &matrix)? {
        return attr::get(c, &value, "H");
    }
    // Evaluate both tuple members before the short-circuiting isinstance tests.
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
    if c.host.instance_of(&value, &numpy)? || c.host.instance_of(&value, &scipy)? {
        let conjugate = attr::call(c, &value, "conjugate", vec![])?;
        return attr::call(c, &conjugate, "transpose", vec![]);
    }
    Err(bela_core::Error::Type(format!(
        "Expected sympy/numpy/scipy.sparse matrix, got: {}",
        c.host.repr(&value)?
    ))
    .into())
}
pub static MATRIX_DAGGER: Op = Op::function(
    "matrix_dagger",
    "sympy.physics.quantum.matrixutils.matrix_dagger",
    &[pos("e", Ty::Any)],
    Ty::Any,
    dagger,
)
.borrow_objects();
crate::register_ops! { MATRIX_DAGGER }
