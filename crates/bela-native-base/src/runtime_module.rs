//! Canonical mutable module variables for standalone runtime metadata.

use crate::Value;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

static VARIABLES: LazyLock<Mutex<HashMap<(String, String), Value>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn get(module: &str, name: &str) -> Option<Value> {
    VARIABLES
        .lock()
        .unwrap()
        .get(&(module.into(), name.into()))
        .cloned()
}

pub fn set(module: &str, name: &str, value: Value) {
    let previous = VARIABLES
        .lock()
        .unwrap()
        .insert((module.into(), name.into()), value);
    // A runtime value can own finalizers which reenter metadata operations.
    drop(previous);
}
