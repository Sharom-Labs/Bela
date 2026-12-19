//! Source's captured prod(reversed(self.circuit)), without a nominal Qasm model.
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
const HOME: &str = "sympy.physics.quantum.qasm";
// The default raw scalar primitive intentionally excludes owned matrices.
// Project genuine MatrixBase values only; retain their existing class policy.
fn multiply(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    let project = |value: &Value| -> Result<Option<bela_core::matrix_data::Matrix>> {
        match value {
            Value::Expr(expr) if bela_matrices::is_matrix(expr) => Ok(Some(c.host.matrix(value)?)),
            Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
                let matrix = matrix_owner::values::borrow(&__matrix).expect("matrix reader");
                Ok(Some(matrix.0.clone()))
            }
            Value::Shared(object) => bela_native_matrix_support::storage::matrix(object),
            _ => Ok(None),
        }
    };
    let (lmatrix, rmatrix) = (project(left)?, project(right)?);
    let (lmat, rmat) = (lmatrix.is_some(), rmatrix.is_some());
    match (lmat, rmat) {
        (true, true) => {
            let (a, b) = (c.host.matrix(left)?, c.host.matrix(right)?);
            if a.cols != b.rows {
                return Err(crate::error::transport(
                    bela_core::matrix_data::MatrixError::Shape(format!(
                        "Matrix size mismatch: ({}, {}) * ({}, {}).",
                        a.rows, a.cols, b.rows, b.cols
                    )),
                ));
            }
            c.host
                .matrix_classof(c.core, left, right, c.core.matrix_multiply(&a, &b, None))
        }
        (true, false) | (false, true) => {
            let (value, scalar) = if lmat { (left, right) } else { (right, left) };
            let matrix = c.host.matrix(value)?;
            let scalar = c.sympify_expr(scalar)?;
            let product = c.core.matrix_scalar_mul(&matrix, &scalar, !lmat);
            c.host.matrix_like(c.core, value, product)
        }
        _ => crate::raw_ops::binary(c, crate::Arith::Mul, left, right),
    }
}
fn circuit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let product = base::global_value(c, HOME, "prod", Value::Builtin("_qasm_prod86"))?;
    let reversed = base::global_value(c, HOME, "reversed", Value::Builtin("_qasm_reversed86"))?;
    let input = attr::get(c, &a.value(0), "circuit")?;
    let reversed = if matches!(reversed, Value::Builtin("_qasm_reversed86")) {
        iter::reversed(c, &input)?
    } else {
        base::construct(c, &reversed, vec![input], vec![])?
    };
    if !matches!(product, Value::Builtin("_qasm_prod86")) {
        return base::construct(c, &product, vec![reversed], vec![]);
    }
    let iterator = iter::of(c, &reversed)?;
    let mut result = Value::int(1);
    while let Some(item) = c.host.next_object(&iterator)? {
        result = multiply(c, &result, &item)?;
    }
    Ok(result)
}
pub static QASM_GET_CIRCUIT: Op = Op::method(
    "Qasm.get_circuit",
    "sympy.physics.quantum.qasm.Qasm.get_circuit",
    "Qasm",
    &[pos("self", Ty::Any)],
    Ty::Any,
    circuit,
)
.borrow_objects();
crate::register_ops! { QASM_GET_CIRCUIT }
