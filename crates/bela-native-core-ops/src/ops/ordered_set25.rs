//! Shared-table operations of `sympy.core.containers` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `remove(self, value)`
pub static ORDEREDSET_REMOVE: Op = Op::method(
    "OrderedSet.remove",
    "sympy.core.containers.OrderedSet.remove",
    "OrderedSet",
    &[pos("self", Ty::Any), pos("value", Ty::Any)],
    Ty::Any,
    orderedset_remove,
)
.borrow_objects();

fn orderedset_remove(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let value = a.value(1);
    if !slot::contains(c, &this, &value)? {
        return Err(c.host.key_error(value)?);
    }
    attr::call(c, &this, "discard", vec![value])?;
    Ok(Value::None)
}

crate::register_ops! {
    ORDEREDSET_REMOVE,
}
