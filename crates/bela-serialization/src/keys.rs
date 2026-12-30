//! The keys of dicts and the elements of sets.

use std::collections::HashSet;

use bela_core::{Expr, Node, Number};
use num_bigint::BigInt;
use num_traits::FromPrimitive as _;

use crate::error::{Error, Result};
use crate::value::Value;

/// What the engine and Python compare. `1`, `True`, and `1.0` are equal in
/// Python. `Integer(1)` equals the first two, and not `1.0`.
#[derive(PartialEq, Eq, Hash)]
enum Key {
    Number(BigInt),
    Integer(BigInt),
    /// Python would keep several, but nothing tells them apart in a file.
    NaN,
    Str(std::sync::Arc<str>),
    Expr(Expr),
    /// Compared by its number in the file only.
    Node(u64),
}

fn key(value: &Value, number: u64) -> Key {
    let integral = |bits: u64| {
        let x = f64::from_bits(bits);
        BigInt::from_f64(x).filter(|_| x.fract() == 0.0)
    };
    match value {
        Value::Float(x) if f64::from_bits(*x).is_nan() => Key::NaN,
        Value::Complex(re, im) if [re, im].iter().any(|x| f64::from_bits(**x).is_nan()) => Key::NaN,
        Value::Bool(b) => Key::Number(u8::from(*b).into()),
        Value::Int(n) => Key::Number(n.clone()),
        Value::Float(x) => integral(*x).map_or(Key::Node(number), Key::Number),
        Value::Complex(re, im) if f64::from_bits(*im) == 0.0 => {
            integral(*re).map_or(Key::Node(number), Key::Number)
        }
        Value::Str(s) => Key::Str(s.clone()),
        Value::Expr(e) => match e.node() {
            Node::Number(Number::Integer(i)) => Key::Integer(i.to_big()),
            _ => Key::Expr(e.clone()),
        },
        _ => Key::Node(number),
    }
}

fn twice() -> Error {
    Error::Limit("a file cannot hold a set or dict with two equal elements or keys".into())
}

/// Refuse equal keys (or elements), as far as they can be told cheaply.
pub(crate) fn check_different<'a>(keys: impl IntoIterator<Item = (&'a Value, u64)>) -> Result<()> {
    let mut seen = HashSet::new();
    let mut numbers = HashSet::new();
    for (value, number) in keys {
        let key = key(value, number);
        if let (Value::Bool(_) | Value::Int(_), Key::Number(n)) = (value, &key)
            && !seen.insert(Key::Integer(n.clone()))
        {
            return Err(twice());
        }
        if key == Key::NaN && seen.contains(&key) {
            return Err(Error::Limit(
                "a file cannot hold a set or dict with several NaNs".into(),
            ));
        }
        if !seen.insert(key) || !numbers.insert(number) {
            return Err(twice());
        }
    }
    Ok(())
}
