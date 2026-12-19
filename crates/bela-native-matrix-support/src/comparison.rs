//! The pre-extraction core matrix equality projection, owned with matrices.
use bela_native_base::{Result, Value};
pub fn image(value: &Value) -> Result<Option<bela_core::matrix_data::Matrix>> {
    Ok(match value {
        value if super::get(value).is_some() => Some(super::get(value).unwrap().0.clone()),
        Value::Shared(owner) => super::storage::matrix(owner)?,
        Value::Expr(expr) if bela_matrices::expressions::is_explicit(expr) => {
            Some(bela_core::matrix_node::to_matrix(expr)?)
        }
        _ => None,
    })
}
fn equal(a: &Value, b: &Value) -> Result<Option<bool>> {
    Ok(match (image(a)?, image(b)?) {
        (Some(a), Some(b)) => Some(a == b),
        _ => None,
    })
}
static CALLBACK: fn(&Value, &Value) -> Result<Option<bool>> = equal;
pub static SERVICE: bela_native_base::registry::Service = bela_native_base::registry::Service {
    key: "matrix.equality",
    value: &CALLBACK,
};
