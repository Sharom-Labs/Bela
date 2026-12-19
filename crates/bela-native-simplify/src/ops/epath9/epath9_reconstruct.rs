//! EPath iterable reconstruction: `type(original)(items)` through the
//! general constructor service (G29, `object::construct::construct_like`).
use crate::{Ctx, Result, Value};

/// `type(original)(items)` for an iterable's reconstruction.
pub fn iterable(c: &Ctx<'_>, original: &Value, items: Value) -> Result<Value> {
    crate::object::construct::construct_like(c, original, vec![items], vec![])
}
