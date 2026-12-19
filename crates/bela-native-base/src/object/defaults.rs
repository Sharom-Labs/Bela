//! Defaults made once per process (G28, contract A7.9): a captured object
//! default ([`crate::Lit::Captured`]) and a shared mutable default
//! ([`crate::Lit::SharedDict`], [`crate::Lit::SharedList`]).
//!
//! The source evaluates a default when it defines the function, so every
//! call that omits the argument gets that one object: `VectorKind()`'s
//! `element_kind` is the `NumberKind` the module held then, and two
//! `SymbolicSystem`s share one `output_eqns` dict. Here each default is one
//! [`Value`]: a captured one is recorded by the runtime when it installs the
//! class (the module's object, see [`capture`]), else on first use as the
//! native named default; a shared container is made on first use. The
//! binder hands that value to every call, and a runtime's signature shows
//! the same object (`__defaults__`).
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::Value;

fn table() -> &'static Mutex<HashMap<String, Value>> {
    static TABLE: OnceLock<Mutex<HashMap<String, Value>>> = OnceLock::new();
    TABLE.get_or_init(Default::default)
}

fn once(key: String, make: impl FnOnce() -> Value) -> Value {
    table()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key)
        .or_insert_with(make)
        .clone()
}

/// The captured default `module.name`: what [`capture`] recorded, else
/// (no runtime installed it) the native named default `name`, recorded now.
pub fn captured(module: &str, name: &'static str) -> Value {
    once(format!("captured:{module}.{name}"), || Value::Builtin(name))
}

/// Record the runtime's object for the captured default `module.name`
/// (when it installs the class): the first record wins, so a default
/// already handed out stays the one object. Returns the recorded value.
pub fn capture(module: &str, name: &str, value: Value) -> Value {
    once(format!("captured:{module}.{name}"), || value)
}

/// Whether `module.name` has been captured.
pub fn is_captured(module: &str, name: &str) -> bool {
    table()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains_key(&format!("captured:{module}.{name}"))
}

/// The one `{}` default labelled `label`.
pub fn shared_dict(label: &str) -> Value {
    once(format!("dict:{label}"), || {
        Value::Shared(super::dict::new(super::dict::Flavor::Dict).object())
    })
}

/// The one `[]` default labelled `label`.
pub fn shared_list(label: &str) -> Value {
    once(format!("list:{label}"), || {
        Value::Shared(super::list::new(Vec::new()).object())
    })
}
