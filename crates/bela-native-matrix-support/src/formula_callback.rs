//! Shared callback boundary for vector and matrix tabulation.
use bela_core::{Error, Expr};
use bela_native_base::{Ctx, NativeError, Result, Value};

pub fn require_callable(c: &Ctx<'_>, f: &Value) -> Result<()> {
    if !c.host.is_callable(f) {
        return Err(Error::Type("formula must be callable".into()).into());
    }
    Ok(())
}

pub fn trace(c: &Ctx<'_>, f: &Value, names: &[&str]) -> Result<Option<Expr>> {
    if let Some(lambda) = f.as_expr().filter(|e| bela_core::lambda::is_lambda(e)) {
        return Ok(Some(lambda.clone()));
    }
    let indices = bela_matrix::native::formula_indices(c.core, names)?;
    let Some(body) = c.host.trace_index_formula(f, &indices)? else {
        return Ok(None);
    };
    let body = c.sympify_expr(&body)?;
    Ok(Some(c.core.lambda_new(&c.core.tuple_(indices), &body)?))
}

pub fn call(c: &Ctx<'_>, f: &Value, indices: &[usize]) -> bela_core::Result<Expr> {
    let args = indices.iter().map(|&i| Value::int(i as i64)).collect();
    c.host
        .call_kw_preserving(f, args, vec![])
        .and_then(|value| c.sympify_expr(&value))
        .map_err(NativeError::into_core)
}
