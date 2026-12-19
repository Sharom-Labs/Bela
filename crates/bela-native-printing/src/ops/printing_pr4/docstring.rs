//! Early-exit docstring limit traversal over actual captured runtime classes.
use super::protocol::*;
use crate::object::attr;
use crate::{Ctx, Result, Value};
fn too_large(c: &Ctx<'_>, n: &Names, e: &Value, limit: i64, count: &mut i64) -> Result<bool> {
    if let Some(e) = c.host.native_expression(e)? {
        return Ok(bela_printing::lambdify::too_large(&e, limit, count));
    }
    let children = if n.basic(c, e)? {
        Some(attr::get(c, e, "args")?)
    } else if n.iterable(c, e)? {
        Some(e.clone())
    } else {
        None
    };
    if let Some(children) = children {
        let it = c.host.iterator(&children)?;
        while let Some(child) = c.host.next_object(&it)? {
            if too_large(c, n, &child, limit, count)? {
                return Ok(true);
            }
        }
    }
    *count += 1;
    Ok(*count > limit)
}
pub fn run(c: &Ctx<'_>, a: &crate::bind::Args) -> Result<Value> {
    let limit = c.index(&a.value(1), "limit")?;
    let mut count = c.index(&a.value(2), "count")?;
    let bindings = a.value(3);
    let n = if nil(c, &bindings) {
        Names::new(c)?
    } else {
        let bindings = c.host.tuple_items(&bindings)?;
        if bindings.len() != 7 {
            return Err(
                bela_core::Error::Type("expected seven captured printing types".into()).into(),
            );
        }
        Names::captured(&bindings)
    };
    let result = too_large(c, &n, &a.value(0), limit, &mut count)?;
    Ok(Value::Tuple(vec![Value::Bool(result), Value::int(count)]))
}
