//! Compatibility helpers above the neutral runtime, sharing one result owner.
use super::MatrixHost;
pub use super::values::of;
use bela_core::matrix_data::Matrix;
use bela_native_base::{Ctx, Op, Result, Value};
pub fn run_op(
    ctx: &Ctx<'_>,
    op: &'static Op,
    positional: Vec<Value>,
    keywords: Vec<(&str, Value)>,
) -> Result<Value> {
    let a = bela_native_base::bind::bind(op, positional, keywords)?;
    op.run(ctx, &a)
}
pub fn call_method(
    ctx: &Ctx<'_>,
    op: &'static Op,
    recv: Value,
    args: Vec<Value>,
    keywords: Vec<(&str, Value)>,
) -> Result<Value> {
    let name = op.short_name();
    if super::values::get(&recv).is_none() && ctx.host.overrides(&recv, name) {
        let kw = keywords
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        return ctx.host.call_method(&recv, name, args, kw);
    }
    let mut pos = vec![recv];
    pos.extend(args);
    run_op(ctx, op, pos, keywords)
}
pub fn matrix_of(ctx: &Ctx<'_>, v: &Value) -> Result<Matrix> {
    match super::values::get(v) {
        Some(m) => Ok(m.0.clone()),
        None => ctx.host.matrix(v),
    }
}
pub fn is_matrix_base(ctx: &Ctx<'_>, v: &Value) -> bool {
    if super::values::get(v).is_some() {
        return true;
    }
    match v {
        Value::Shared(object) => object
            .typed::<bela_core::matrix_data::MatrixStorage>()
            .is_some(),
        Value::Expr(e) => bela_matrices::expressions::is_explicit(e),
        Value::Foreign(_) => ctx.host.is_explicit_matrix(v),
        _ => false,
    }
}

/// A matrix argument as dense entries, whether native or a dialect matrix.
/// Transforms and rotations take their linear part through this.
pub fn dense_view(c: &Ctx<'_>, value: &Value) -> Result<bela_core::matrix_data::Matrix> {
    if let Some(e) = value
        .as_expr()
        .filter(|e| bela_matrix::native::is_matrix(e))
    {
        return Ok(bela_matrix::native::to_dense(c.core, &c.core.import(e)?)?);
    }
    Ok(matrix_of(c, value)?)
}
