//! The configuration of the polynomial algorithms, from
//! `sympy/polys/polyconfig.py`: `setup(key, value)` sets an item (or resets
//! it to its default) and the algorithms `query` it.

use std::cell::RefCell;
use std::collections::HashMap;

/// A configuration value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Str(String),
}

/// Decode a `SYMPY_<KEY>` environment value using the legacy configuration grammar.
pub fn parse_configuration_value(s: &str) -> Value {
    match s {
        "True" => Value::Bool(true),
        "False" => Value::Bool(false),
        _ => match s.parse::<i64>() {
            Ok(n) => Value::Int(n),
            Err(_) => Value::Str(s.trim_matches(['\'', '"']).to_string()),
        },
    }
}

/// SymPy's `_default_config`.
pub const DEFAULTS: &[(&str, Value)] = &[
    ("USE_COLLINS_RESULTANT", Value::Bool(false)),
    ("USE_SIMPLIFY_GCD", Value::Bool(true)),
    ("USE_HEU_GCD", Value::Bool(true)),
    ("USE_IRREDUCIBLE_IN_FACTOR", Value::Bool(false)),
    ("USE_CYCLOTOMIC_FACTOR", Value::Bool(true)),
    ("EEZ_RESTART_IF_NEEDED", Value::Bool(true)),
    ("EEZ_NUMBER_OF_CONFIGS", Value::Int(3)),
    ("EEZ_NUMBER_OF_TRIES", Value::Int(5)),
    ("EEZ_MODULUS_STEP", Value::Int(2)),
];

/// The string-valued defaults (`const` can't hold a `String`).
const STR_DEFAULTS: &[(&str, &str)] = &[
    ("GF_IRRED_METHOD", "rabin"),
    ("GF_FACTOR_METHOD", "zassenhaus"),
    ("GROEBNER", "buchberger"),
];

thread_local! {
    static CONFIG: RefCell<HashMap<String, Value>> = RefCell::new(HashMap::new());
}

/// This thread's configuration items set by [`setup`] (captured for a
/// parallel region, so its workers see the caller's configuration).
pub fn snapshot() -> HashMap<String, Value> {
    CONFIG.with(|c| c.borrow().clone())
}

/// Replace this thread's configuration with `items`, returning the old.
pub fn restore(items: HashMap<String, Value>) -> HashMap<String, Value> {
    CONFIG.with(|c| std::mem::replace(&mut *c.borrow_mut(), items))
}

/// The default of `key`, if it is a configuration item.
pub fn default(key: &str) -> Option<Value> {
    DEFAULTS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.clone())
        .or_else(|| {
            STR_DEFAULTS
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| Value::Str(v.to_string()))
        })
}

/// `setup(key, value)`: `None` resets the item to its default; `Err` for
/// an unknown key without a value (SymPy's `KeyError`).
pub fn setup(key: &str, value: Option<Value>) -> Result<(), String> {
    let key = key.to_uppercase();
    let v = match value {
        Some(v) => v,
        None => default(&key).ok_or_else(|| key.clone())?,
    };
    CONFIG.with(|c| c.borrow_mut().insert(key, v));
    Ok(())
}

/// `query(key)`: the current value (the default unless set).
pub fn query(key: &str) -> Option<Value> {
    let key = key.to_uppercase();
    CONFIG
        .with(|c| c.borrow().get(&key).cloned())
        .or_else(|| default(&key))
}

/// A boolean item.
pub fn flag(key: &str) -> bool {
    matches!(query(key), Some(Value::Bool(true)))
}

/// An integer item.
pub fn int(key: &str) -> i64 {
    match query(key) {
        Some(Value::Int(n)) => n,
        Some(Value::Bool(b)) => i64::from(b),
        _ => 0,
    }
}

/// A string item.
pub fn string(key: &str) -> String {
    match query(key) {
        Some(Value::Str(s)) => s,
        Some(v) => format!("{v:?}"),
        None => String::new(),
    }
}
