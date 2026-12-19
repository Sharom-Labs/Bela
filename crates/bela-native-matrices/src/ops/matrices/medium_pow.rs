//! Explicit matrix powers through the engine's existing power algorithms.
use crate::object::{attr, compare};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_matrix::MatrixPow;
use bela_matrix::prelude::FunctionsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

pub static MATRIXBASE_POW: Op = Op::method(
    "MatrixBase.pow",
    "sympy.matrices.matrixbase.MatrixBase.pow",
    "MatrixBase",
    &[
        pos("self", Ty::Any),
        pos("exp", Ty::Any),
        opt("method", Ty::Any, Lit::None),
    ],
    Ty::Any,
    matrixbase_pow,
)
.borrow_objects();
crate::register_ops! { MATRIXBASE_POW, }

fn matrixbase_pow(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let method = a.value(2);
    let mut selected = None;
    if !c.host.same_object(&method, &Value::None) {
        for name in ["multiply", "mulsimp", "jordan", "cayley"] {
            if compare::equal(c, &Value::Str(name.into()), &method)? {
                selected = Some(name);
                break;
            }
        }
        if selected.is_none() {
            return Err(bela_core::Error::Type("No such method".into()).into());
        }
    }
    let matrix = c.host.matrix(&this)?;
    if matrix.rows != matrix.cols {
        return Err(bela_core::matrix_data::MatrixError::NonSquare(String::new()).into());
    }
    let exponent = c.sympify_expr(&a.value(1))?;
    // The square check belongs before the exponent-one identity shortcut.
    let mut result = c.core.matrix_pow_expr(&matrix, &exponent, selected)?;
    let negative_integer = match exponent.as_number() {
        Some(bela_core::Number::Integer(n)) => n.is_negative(),
        Some(bela_core::Number::Float(n)) => n.is_integer_valued() && n.is_negative(),
        _ => false,
    };
    let original_jordan = selected == Some("jordan")
        || (selected.is_none()
            && matrix.rows == 2
            && exponent
                .as_number()
                .is_some_and(|n| n.to_f64().abs() > 100000.0));
    if original_jordan
        && negative_integer
        && matrix.rows > 1
        && c.core
            .matrix_structure(&matrix, bela_matrix::Structure::Diagonal)
            != Some(true)
    {
        // Source captures jordan_pow on the original receiver before inv().
        // Keep that observable quirk without changing the engine's general
        // (mathematically correct) negative-power operation. Inversion above
        // still runs first, including its singular-matrix exception.
        result = MatrixPow::Matrix(c.core.matrix_pow_jordan(&matrix, &c.core.neg(&exponent)?)?);
    }
    if matches!(exponent.as_number(), Some(bela_core::Number::Integer(n)) if n.is_one()) {
        return Ok(this);
    }
    match result {
        MatrixPow::Matrix(matrix) => {
            if !c.host.exports_containers() {
                if let Value::Shared(object) = &this
                    && object
                        .typed::<bela_core::matrix_data::MatrixStorage>()
                        .is_some()
                {
                    let result = bela_core::matrix_data::MatrixStorage::new(matrix, true);
                    return Ok(Value::Shared(
                        crate::shared::Shared::new(object.kind(), result).object(),
                    ));
                }
            }
            c.host.matrix_like(c.core, &this, matrix)
        }
        MatrixPow::Unevaluated(fallback) => {
            let base = if c.host.exports_containers() {
                Some(c.basic(&attr::call(c, &this, "as_immutable", vec![])?)?)
            } else {
                match &this {
                    Value::Expr(e) if bela_matrices::expressions::is_explicit(e) => {
                        Some(e.clone())
                    }
                    Value::Payload(payload)
                        if bela_native_matrix_support::values::borrow(payload).is_some_and(
                            |m| {
                                matches!(
                                    m.1,
                                    crate::MatrixClass::MutableSparse
                                        | crate::MatrixClass::ImmutableSparse
                                )
                            },
                        ) =>
                    {
                        Some(bela_core::matrix_node::from_matrix_sparse(c.core, &matrix))
                    }
                    _ => None,
                }
            };
            Ok(Value::Expr(if let Some(base) = base {
                bela_matrices::expressions::matpow::new(c.core, &base, &exponent)?
            } else {
                fallback
            }))
        }
    }
}
