//! Tensor evaluation through each factor's live doit protocol.
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_physics::prelude::*;
use bela_physics::quantum::QRole;

fn tensorproduct_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // LOAD_GLOBAL precedes both the self.args lookup and factor evaluation.
    let constructor = base::global_value(
        c,
        "sympy.physics.quantum.tensorproduct",
        "TensorProduct",
        Value::Builtin("_tensor_constructor89"),
    )?;
    let args = attr::get(c, &a.value(0), "args")?;
    let iterator = iter::of(c, &args)?;
    let mut values = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? {
        let native_matrix = !c.host.exports_containers()
            && match &value {
                Value::Expr(expr) => bela_matrices::is_matrix(expr),
                Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
                    true
                }
                Value::Shared(object) => {
                    bela_native_matrix_support::storage::matrix(object)?.is_some()
                }
                _ => false,
            };
        let evaluated = if native_matrix {
            // Terminal explicit-matrix carriers have the MatrixBase method
            // kernel, but no host method lookup for their storage-kind name.
            let operation = crate::find("MatrixBase.doit").expect("registered N17 operation");
            operation.run(
                c,
                &crate::bind::bind(operation, vec![value], a.varkw.clone())?,
            )?
        } else {
            attr::call_kw(c, &value, "doit", vec![], a.varkw.clone())?
        };
        values.push(evaluated);
    }
    if !matches!(constructor, Value::Builtin("_tensor_constructor89")) {
        return base::construct(c, &constructor, values, vec![]);
    }
    let first = values
        .first()
        .ok_or_else(|| bela_core::Error::Index("tuple index out of range".into()))?;
    // The terminal C host's explicit matrices have no Python constructor.
    // Use the same quantum matrix kernel and retain the matrix result carrier.
    if c.host.matrix(first).is_ok() {
        if values.len() == 1 {
            return Ok(first.clone());
        }
        if values.iter().any(|value| c.host.matrix(value).is_err()) {
            // Value::Matrix's generic repr uses the global expression context.
            // Project here in the caller's context before formatting the tuple.
            let printable = values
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
        let matrices = values
            .iter()
            .map(|v| {
                let matrix = c.host.matrix(v)?;
                Ok(bela_core::matrix_node::from_matrix(c.core, &matrix))
            })
            .collect::<Result<Vec<_>>>()?;
        let result = c.core.matrix_tensor_product(&matrices)?;
        let matrix = c.host.matrix(&Value::Expr(result))?;
        let mut result = c.host.matrix_like(c.core, first, matrix.clone())?;
        for value in values.iter().skip(1) {
            result = c
                .host
                .matrix_classof(c.core, &result, value, matrix.clone())?;
        }
        return Ok(result);
    }
    let expressions = values
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(
        c.core.q_role_new(QRole::TensorProduct, expressions)?,
    ))
}

pub static TENSORPRODUCT_DOIT: Op = Op::method(
    "TensorProduct.doit",
    "sympy.physics.quantum.tensorproduct.TensorProduct.doit",
    "TensorProduct",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    tensorproduct_doit,
)
.borrow_objects();
crate::register_ops! { TENSORPRODUCT_DOIT }
