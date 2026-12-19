//! Matrix-density receiver shape; mathematics remains in the engine.
use crate::op::{pos, varargs};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::Error;
use bela_stats::StatsClass as C;
use bela_stats::class_of;
use bela_stats::prelude::DistContext as _;
use bela_stats::prelude::RandomMatrixContext as _;
#[allow(unused_imports)]
use bela_stats::prelude::*;
fn density(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let source = a.value(0);
    let expr = ctx.sympify_expr(&a.value(1))?;
    if a.op.receiver == Some("MatrixPSpace") {
        if class_of(&expr) != Some(C::RandomMatrixSymbol) {
            return Err(Error::NotImplemented("Currently, no algorithm has been implemented to handle general expressions containing multiple matrix distributions.".into()).into());
        }
        let dist = if matches!(&source, Value::Expr(_)) {
            Value::Expr(ctx.core.pspace_distribution(&ctx.sympify_expr(&source)?)?)
        } else {
            ctx.host.get_attr(&source, "distribution")?
        };
        if ctx.host.overrides(&dist, "pdf") {
            return ctx
                .host
                .call_method_preserving(&dist, "pdf", vec![a.value(1)], vec![]);
        }
        return Ok(Value::Expr(
            ctx.core.dist_pdf(&ctx.sympify_expr(&dist)?, &expr)?,
        ));
    }
    if class_of(&expr) != Some(C::RandomMatrixSymbol) {
        return Err(Error::NotImplemented("Currently, no algorithm has been implemented to handle general expressions containing multiple random matrices.".into()).into());
    }
    let model = if matches!(&source, Value::Expr(_)) {
        ctx.core
            .random_matrix_density_model(&ctx.sympify_expr(&source)?, &expr)?
            .map(Value::Expr)
            .unwrap_or(Value::None)
    } else {
        ctx.host.get_attr(&source, "model")?
    };
    if model.is_none() {
        return Err(Error::Attribute("'NoneType' object has no attribute 'density'".into()).into());
    }
    if ctx.host.overrides(&model, "density") {
        ctx.host
            .call_method_preserving(&model, "density", vec![a.value(1)], vec![])
    } else {
        Ok(Value::Expr(
            ctx.core
                .ensemble_density(&ctx.sympify_expr(&model)?, &expr)?,
        ))
    }
}
macro_rules! matrix_spaces{
 ($($id:ident,$owner:literal,$home:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".compute_density"),concat!("sympy.stats.",$home,".",$owner,".compute_density"),$owner,&[pos("self",Ty::Any),pos("expr",Ty::Any),varargs("args",Ty::Any)],Ty::Any,density).borrow_objects();
 )*}
}
matrix_spaces! {
 MATRIX_DENSITY,"MatrixPSpace","matrix_distributions";
 RANDOM_MATRIX_DENSITY,"RandomMatrixPSpace","random_matrix";
}
