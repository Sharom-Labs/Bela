//! Context-preserving transport of native expression arguments.
use crate::{Ctx, Result, Value};

// Keep table calls in the caller's context; the host-only default call uses
// its process-global context. Runtime globals still go through their host.
pub fn math_argument(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(node) = &value
    {
        return Ok(Value::Expr(c.core.import(node)?));
    }
    Ok(value)
}
