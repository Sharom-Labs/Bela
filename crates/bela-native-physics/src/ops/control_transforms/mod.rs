//! Control transformations using native formulas and live field metadata.
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_physics::control::TfmOp;
#[allow(unused_imports)]
use bela_physics::prelude::*;

fn transpose(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if let Value::Expr(e) = &this {
        return Ok(Value::Expr(ctx.core.control_tfm_op(e, TfmOp::Transpose)?));
    }
    let (matrix, var) = matrix_fields(ctx, &this)?;
    if ctx.host.overrides(&matrix, "transpose") {
        let transposed = ctx.host.call_method(&matrix, "transpose", vec![], vec![])?;
        let m = ctx.host.matrix(&transposed)?;
        return Ok(Value::Expr(ctx.core.control_tfm_from_rational(
            &bela_core::matrix_node::from_matrix(ctx.core, &m),
            &var,
        )?));
    }
    let m = ctx.host.matrix(&matrix)?;
    Ok(Value::Expr(ctx.core.control_tfm_op_of(
        &bela_core::matrix_node::from_matrix(ctx.core, &m),
        &var,
        TfmOp::Transpose,
    )?))
}
macro_rules! method {
    ($id:ident,$owner:literal,$name:literal,$kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!($owner, ".", $name),
            concat!("sympy.physics.control.lti.", $owner, ".", $name),
            $owner,
            &[pos("self", Ty::Any)],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
method!(TF_EXPAND, "TransferFunction", "expand", |ctx, a| Ok(
    Value::Expr(ctx.core.control_tf_expand(&a.basic(ctx, 0)?)?)
));
method!(
    TFM_TRANSPOSE,
    "TransferFunctionMatrix",
    "transpose",
    transpose
);

fn matrix_fields(ctx: &Ctx<'_>, this: &Value) -> Result<(Value, bela_core::Expr)> {
    if let Value::Expr(e) = this {
        Ok((
            Value::Expr(ctx.core.control_matrix_of(e)?),
            ctx.core.control_var(e)?.clone(),
        ))
    } else {
        let matrix = ctx.host.get_method(this, "_expr_mat")?;
        let var = ctx
            .core
            .import(&ctx.basic(&ctx.host.get_attr(this, "var")?)?)?;
        let matrix = if matches!(this, Value::Shared(_)) {
            // Retained model storage may outlive its construction context.
            let mut data = ctx.host.matrix(&matrix)?;
            for entry in &mut data.data {
                *entry = ctx.core.import(entry)?;
            }
            matrix_owner::values::from_arc(std::sync::Arc::new((
                data,
                crate::MatrixClass::ImmutableDense,
            )))
        } else {
            matrix
        };
        Ok((matrix, var))
    }
}
fn matrix_result(ctx: &Ctx<'_>, result: Value, like: &Value) -> Result<Value> {
    if let Some(m) = matrix_owner::get(&(result)) {
        ctx.host.matrix_like(ctx.core, like, m.0.clone())
    } else {
        Ok(result)
    }
}
fn expanded(ctx: &Ctx<'_>, matrix: Value, kw: Vec<(&str, Value)>) -> Result<Value> {
    let result = crate::matrix_support::call_method(
        ctx,
        crate::find("MatrixBase.expand").expect("registered N17 operation"),
        matrix.clone(),
        vec![],
        kw,
    )?;
    matrix_result(ctx, result, &matrix)
}
pub static TFM_EXPAND: Op = Op::method(
    "TransferFunctionMatrix.expand",
    "sympy.physics.control.lti.TransferFunctionMatrix.expand",
    "TransferFunctionMatrix",
    &[pos("self", Ty::Any), crate::op::varkw("hints")],
    Ty::Any,
    |ctx, a| {
        let (matrix, var) = matrix_fields(ctx, &a.value(0))?;
        let kw = a
            .varkw
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        let result = expanded(ctx, matrix, kw)?;
        let m = crate::matrix_support::matrix_of(ctx, &result)?;
        Ok(Value::Expr(ctx.core.control_tfm_from_rational(
            &bela_core::matrix_node::from_matrix(ctx.core, &m),
            &var,
        )?))
    },
)
.borrow_objects();
pub static TFM_EVAL_FREQUENCY: Op = Op::method(
    "TransferFunctionMatrix.eval_frequency",
    "sympy.physics.control.lti.TransferFunctionMatrix.eval_frequency",
    "TransferFunctionMatrix",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (matrix, var) = matrix_fields(ctx, &a.value(0))?;
        let other = Value::Expr(ctx.sympify_expr(&a.value(1))?);
        let result = crate::matrix_support::call_method(
            ctx,
            crate::find("MatrixBase.subs").expect("registered N17 operation"),
            matrix.clone(),
            vec![Value::Expr(var), other],
            vec![],
        )?;
        let result = matrix_result(ctx, result, &matrix)?;
        expanded(ctx, result, vec![])
    },
)
.borrow_objects();
