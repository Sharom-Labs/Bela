//! Attributes of an operation's function object.
//!
//! SymPy keeps some settings as attributes of a function object
//! (`dynamicsymbols._t`, the time symbol, and `dynamicsymbols._str`, the
//! derivative mark the vector printers use), which callers reassign. A
//! kernel reads them through [`crate::Host::op_attribute`]: the Python host
//! reads the function object's own attribute (its `__dict__`), the native
//! host this store, which C sets with `bela_op_attr_set`. An attribute
//! nobody set has the operation's initial value (the kernel's default).

use std::sync::{Mutex, OnceLock};

use crate::op::Op;
use crate::value::Value;

type Store = Mutex<Vec<(&'static str, String, Value)>>;

fn store() -> &'static Store {
    static S: OnceLock<Store> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// The value set for `op`'s attribute `name`, if any.
pub fn get(op: &Op, name: &str) -> Option<Value> {
    let s = store().lock().ok()?;
    s.iter()
        .find(|(o, n, _)| *o == op.name && n == name)
        .map(|(_, _, v)| v.clone())
}

/// Set `op`'s attribute `name` (None restores the initial value).
pub fn set(op: &'static Op, name: &str, value: Option<Value>) {
    let Ok(mut s) = store().lock() else {
        return;
    };
    s.retain(|(o, n, _)| !(*o == op.name && n == name));
    if let Some(v) = value {
        s.push((op.name, name.to_owned(), v));
    }
}
