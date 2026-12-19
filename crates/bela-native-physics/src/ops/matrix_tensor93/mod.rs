//! Quantum matrix tensor products over live backend helpers and native matrices.
use crate::object::{attr, base};
use crate::op::{Op, Ty, varargs};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_physics::prelude::*;
const HOME: &str = "sympy.physics.quantum.matrixutils";
fn first(values: &[Value]) -> Result<Value> {
    values
        .first()
        .cloned()
        .ok_or_else(|| bela_core::Error::Index("tuple index out of range".into()).into())
}
fn is_kind(c: &Ctx<'_>, values: &[Value], name: &str, default: &'static str) -> Result<bool> {
    let test = base::global_value(
        c,
        HOME,
        "isinstance",
        Value::Builtin("_tensor_isinstance93"),
    )?;
    let value = first(values)?;
    let kind = base::global_value(c, HOME, name, Value::Class(default.into()))?;
    if !matches!(test, Value::Builtin("_tensor_isinstance93")) {
        return c.truthy(&base::construct(c, &test, vec![value, kind], vec![])?);
    }
    if !c.host.exports_containers()
        && name == "MatrixBase"
        && matches!(&kind, Value::Class(k) if k.as_ref() == "MatrixBase")
        && c.host.matrix(&value).is_ok()
    {
        return Ok(true);
    }
    c.host.instance_of(&value, &kind)
}
fn matrix_tensor_product(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    for (name, class, helper, native) in [
        (
            "MatrixBase",
            "MatrixBase",
            "_sympy_tensor_product",
            &SYMPY_TENSOR,
        ),
        (
            "numpy_ndarray",
            "numpy.ndarray",
            "_numpy_tensor_product",
            &NUMPY_TENSOR,
        ),
        (
            "scipy_sparse_matrix",
            "scipy.sparse.spmatrix",
            "_scipy_sparse_tensor_product",
            &SCIPY_TENSOR,
        ),
    ] {
        if is_kind(c, &a.varargs, name, class)? {
            let function = base::global_value(c, HOME, helper, Value::Builtin(native.name))?;
            if matches!(&function, Value::Builtin(key) if *key == native.name) {
                return native.run(
                    c,
                    &crate::bind::bind(native, a.varargs.clone(), Vec::<(String, Value)>::new())?,
                );
            }
            return base::construct(c, &function, a.varargs.clone(), vec![]);
        }
    }
    Ok(Value::None)
}
fn sympy_tensor(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // This helper imports the concrete matrix implementation at call time.
    let implementation = base::global_value(
        c,
        "sympy.matrices.expressions.kronecker",
        "matrix_kronecker_product",
        Value::Builtin("_tensor_matrices93"),
    )?;
    let original = base::global_value(
        c,
        "sympy.matrices.expressions.kronecker",
        "_native_matrix_kronecker_reference",
        Value::None,
    )?;
    if !matches!(implementation, Value::Builtin("_tensor_matrices93"))
        && !c.host.same_object(&implementation, &original)
    {
        return base::construct(c, &implementation, a.varargs.clone(), vec![]);
    }
    if a.varargs.iter().any(|value| c.host.matrix(value).is_err()) {
        let printable = a
            .varargs
            .iter()
            .map(|value| {
                Ok(match c.host.matrix(value) {
                    Ok(matrix) => {
                        Value::Expr(bela_core::matrix_node::from_matrix(c.core, &matrix))
                    }
                    Err(_) => value.clone(),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        return Err(bela_core::Error::Type(format!(
            "Sequence of Matrices expected, got: {}",
            c.host.repr(&Value::Tuple(printable))?
        ))
        .into());
    }
    let first = first(&a.varargs)?;
    if a.varargs.len() == 1 {
        return Ok(first);
    }
    let matrices = a
        .varargs
        .iter()
        .map(|value| {
            Ok(bela_core::matrix_node::from_matrix(
                c.core,
                &c.host.matrix(value)?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let result = c.core.matrix_tensor_product(&matrices)?;
    let matrix = c.host.matrix(&Value::Expr(result))?;
    let mut result = c.host.matrix_like(c.core, &first, matrix.clone())?;
    for value in a.varargs.iter().skip(1) {
        result = c
            .host
            .matrix_classof(c.core, &result, value, matrix.clone())?;
    }
    Ok(result)
}
fn numpy_tensor(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let np = base::global_value(c, HOME, "np", Value::None)?;
    if !c.truthy(&np)? {
        return Err(bela_core::Error::Import(String::new()).into());
    }
    let mut answer = first(&a.varargs)?;
    for item in a.varargs.iter().skip(1) {
        let np = base::global_value(c, HOME, "np", Value::None)?;
        answer = attr::call(c, &np, "kron", vec![answer, item.clone()])?;
    }
    Ok(answer)
}
fn scipy_tensor(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let sparse = base::global_value(c, HOME, "sparse", Value::None)?;
    if !c.truthy(&sparse)? {
        return Err(bela_core::Error::Import(String::new()).into());
    }
    let mut answer = first(&a.varargs)?;
    for item in a.varargs.iter().skip(1) {
        let sparse = base::global_value(c, HOME, "sparse", Value::None)?;
        answer = attr::call(c, &sparse, "kron", vec![answer, item.clone()])?;
    }
    let sparse = base::global_value(c, HOME, "sparse", Value::None)?;
    attr::call(c, &sparse, "csr_matrix", vec![answer])
}
pub static MATRIX_TENSOR_PRODUCT: Op = Op::function(
    "matrix_tensor_product",
    "sympy.physics.quantum.matrixutils.matrix_tensor_product",
    &[varargs("product", Ty::Any)],
    Ty::Any,
    matrix_tensor_product,
)
.borrow_objects();
pub static SYMPY_TENSOR: Op = Op::function(
    "_sympy_tensor_product",
    "sympy.physics.quantum.matrixutils._sympy_tensor_product",
    &[varargs("matrices", Ty::Any)],
    Ty::Any,
    sympy_tensor,
)
.borrow_objects();
pub static NUMPY_TENSOR: Op = Op::function(
    "_numpy_tensor_product",
    "sympy.physics.quantum.matrixutils._numpy_tensor_product",
    &[varargs("product", Ty::Any)],
    Ty::Any,
    numpy_tensor,
)
.borrow_objects();
pub static SCIPY_TENSOR: Op = Op::function(
    "_scipy_sparse_tensor_product",
    "sympy.physics.quantum.matrixutils._scipy_sparse_tensor_product",
    &[varargs("product", Ty::Any)],
    Ty::Any,
    scipy_tensor,
)
.borrow_objects();
crate::register_ops! { MATRIX_TENSOR_PRODUCT, SYMPY_TENSOR, NUMPY_TENSOR, SCIPY_TENSOR }
