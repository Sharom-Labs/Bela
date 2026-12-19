//! Source inequality wrappers; mathematical inputs cross an ordinary source
//! representation boundary, while actual owners retain live equality slots.
//! Scaffolded with just new-op --class for PolyRing and PolyElement.
pub use super::ring_general14::POLYRING_DUNDER_NE;
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub fn negate_equal(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    let result = match c.host.runtime_equal(left, right)? {
        Some(result) => result,
        None => crate::object::compare::rich_equal(c, left, right)?,
    };
    Ok(Value::Bool(!c.host.truthy(&result)?))
}
crate::register_ops! { POLYRING_DUNDER_NE, }
