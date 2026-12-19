//! Text of engine objects: Python's `repr`, with CPython's recursion guard.
use std::cell::RefCell;
use std::collections::HashSet;

use crate::{Ctx, Result, Value};

thread_local! {
    static ACTIVE: RefCell<HashSet<usize>> = RefCell::new(HashSet::new());
}

/// Run `body` unless `identity` is already being printed on this thread, in
/// which case the text is `placeholder` (`[...]`, `{...}`).
pub fn guarded(
    identity: usize,
    placeholder: &str,
    body: impl FnOnce() -> Result<String>,
) -> Result<String> {
    if !ACTIVE.with(|a| a.borrow_mut().insert(identity)) {
        return Ok(placeholder.into());
    }
    struct Leave(usize);
    impl Drop for Leave {
        fn drop(&mut self) {
            ACTIVE.with(|a| a.borrow_mut().remove(&self.0));
        }
    }
    let _leave = Leave(identity);
    body()
}

/// `repr(value)`: engine containers recursively, other values as usual.
pub fn of(c: &Ctx<'_>, value: &Value) -> Result<String> {
    if let Some(state) = super::list::of(value) {
        return super::list::repr(c, &state);
    }
    if let Some(state) = super::dict::of(value) {
        return super::dict::repr(c, &state);
    }
    if let Some(state) = super::set::of(value) {
        return super::set::repr(c, &state);
    }
    if let Some(state) = super::instance::of(value) {
        return super::instance::repr(c, &state);
    }
    if let (Value::Shared(o), Some(_)) = (value, super::iter::view_of(value)) {
        return (super::iter::VIEW_PROTOCOLS.repr.expect("view repr"))(o, c);
    }
    value.py_repr()
}

/// Validate and consume a special-method text result without replacing the
/// object retained by a runtime attribute or field. A native instance can read
/// a live runtime class namespace without itself having been exported yet.
pub fn string_result(c: &Ctx<'_>, owner: &Value, value: &Value, slot: &str) -> Result<String> {
    if let Some(text) = c.string_value(value) {
        return Ok(text);
    }
    if let Some(state) = super::instance::of(owner) {
        let spec = super::instance::spec(&state)?;
        if let Some(class) = super::class::mro(spec).find_map(super::class::class_view)
            && let Some(text) = class.string_result(value, slot)?
        {
            return Ok(text);
        }
    }
    Err(bela_core::Error::Type(format!(
        "{slot} returned non-string (type {})",
        c.host.type_name(value)
    ))
    .into())
}
