//! Native equality, ordering, collection inspection and random state.

pub mod inexact;

use super::{Host, Items, NativeHost, native_float, native_truthy};
use crate::error::{NativeError, Result};
use crate::value::Value;
use num_bigint::BigInt;
use bela_core::{Context, Error, Expr, Node, Number};

/// Project explicit matrix carriers into the existing core equality primitive.
/// This is a transport boundary, not a second matrix comparison policy.

pub fn exact_number(v: &Value) -> Option<(BigInt, BigInt)> {
    match v {
        Value::Int(i) => Some((i.to_big(), BigInt::from(1))),
        Value::Bool(x) => Some((BigInt::from(u8::from(*x)), BigInt::from(1))),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => Some((i.to_big(), BigInt::from(1))),
            Some(Number::Rational(r)) => Some((r.numer().to_big(), r.denom().to_big())),
            _ => None,
        },
        Value::Payload(p) => inexact::fraction(p),
        _ => None,
    }
}

fn primitive_number(value: &Value) -> Option<(BigInt, BigInt)> {
    if let Value::Float(value) = value {
        let ratio = num_rational::BigRational::from_float(*value)?;
        Some((ratio.numer().clone(), ratio.denom().clone()))
    } else {
        exact_number(value)
    }
}

fn plain_number(value: &Value) -> bool {
    matches!(value, Value::Int(_) | Value::Bool(_) | Value::Float(_))
}

/// The native `a == b`: expressions structurally, Python's numbers (and
/// SymPy's) by value, strings by text, sequences item by item.
pub fn native_eq(a: &Value, b: &Value) -> bool {
    // Exact domain scalars use the same numeric projection as ordering.
    // In particular ZZ's int coefficients equal plain Python integers.

    // Symbolic numbers do not use builtin float/int numeric equality.
    // Float.__eq__ converts a builtin float to a 53-bit symbolic Float;
    // Integer(1) != 1.0, and Float(1, 50) != 1.0 (precision matters).
    if let (Value::Float(value), Value::Expr(expr)) | (Value::Expr(expr), Value::Float(value)) =
        (a, b)
    {
        return matches!(
            (expr.as_number(), bela_core::number::Float::new(*value)),
            (Some(Number::Float(symbolic)), Some(plain)) if *symbolic == plain
        );
    }
    if let Some(equal) = inexact::equal(a, b) {
        return equal;
    }

    match (a, b) {
        (Value::Payload(_), _) => matches!(
            crate::payload::compare(
                &crate::protocols::native_ctx(),
                a,
                b,
                crate::payload::CompareOp::Eq,
            ),
            Some(Ok(crate::payload::Attempt::Handled(Value::Bool(true))))
        ),
        _ if plain_number(a) && plain_number(b) => {
            match (primitive_number(a), primitive_number(b)) {
                (Some((p, q)), Some((r, s))) => p * s == r * q,
                _ => matches!((a, b), (Value::Float(x), Value::Float(y)) if x == y),
            }
        }
        (Value::Expr(x), Value::Expr(y)) if x == y => true,
        // Basic argument tuples can retain genuine Basic parent owners.
        // Recurse through their normal key equality instead of treating those
        // parents as unequal simply because they are not scalar Expr values.
        (Value::Shared(_), Value::Shared(_))
            if crate::object::instance::basic(a).is_some()
                && crate::object::instance::basic(b).is_some() =>
        {
            crate::object::key::equal(a, b)
        }
        (Value::Bool(flag), Value::Expr(e)) | (Value::Expr(e), Value::Bool(flag))
            if matches!(
                e.node(),
                Node::Special(bela_core::Special::True | bela_core::Special::False)
            ) =>
        {
            *flag == matches!(e.node(), Node::Special(bela_core::Special::True))
        }
        (Value::None, Value::None) | (Value::NotImplemented, Value::NotImplemented) => true,
        (Value::ClassIdentity(x), Value::ClassIdentity(y)) => {
            crate::class_identity::Identity::same(x, y)
        }

        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Bytes(x), Value::Bytes(y)) => x == y,
        (Value::Random(x), Value::Random(y)) => std::sync::Arc::ptr_eq(x, y),
        (Value::List(x), Value::List(y)) | (Value::Tuple(x), Value::Tuple(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|(p, q)| NativeHost.same_object(p, q) || native_eq(p, q))
        }
        _ => match (exact_number(a), exact_number(b)) {
            (Some((p, q)), Some((r, s))) => p * s == r * q,
            _ => match (a, b) {
                (Value::Float(_), _) | (_, Value::Float(_)) => {
                    matches!((native_float(a), native_float(b)), (Some(x), Some(y)) if x == y)
                }
                _ => false,
            },
        },
    }
}

/// The native `bool(a op b)` (see [`Host::compare`]).
pub fn native_compare(op: &str, a: &Value, b: &Value) -> Result<bool> {
    // The existing value comparison consumes builtin sequence data. Borrowed
    // object-model containers cross that mechanical codec boundary here too.
    let c = crate::protocols::native_ctx();
    let (a, b) = (
        crate::object::argument::adapt(&c, a.clone())?,
        crate::object::argument::adapt(&c, b.clone())?,
    );
    native_compare_values(op, &a, &b)
}

fn native_compare_values(op: &str, a: &Value, b: &Value) -> Result<bool> {
    use std::cmp::Ordering;
    let plain = plain_number;
    let ord = |value| compare_order(op, value);
    match (a, b) {
        (Value::List(x), Value::List(y)) | (Value::Tuple(x), Value::Tuple(y)) => {
            for (left, right) in x.iter().zip(y) {
                if !NativeHost.same_object(left, right) && !native_eq(left, right) {
                    return native_compare_values(op, left, right);
                }
            }
            return Ok(ord(Some(x.len().cmp(&y.len()))));
        }
        (Value::Str(x), Value::Str(y)) => return Ok(ord(Some(x.cmp(y)))),
        _ => {}
    }
    if let Some(result) = inexact::compare(op, a, b) {
        return result;
    }
    // GaussianElement defines only __lt__, comparing [imaginary, real].
    // > reflects that method; <= and >= are genuinely unsupported unless
    // their containing sequences finish via equal items/prefix lengths.

    if plain(a) && plain(b) {
        if let (Some((p, q)), Some((r, s))) = (primitive_number(a), primitive_number(b)) {
            return Ok(ord(Some((p * s).cmp(&(r * q)))));
        }
        // At least one float is nonfinite. Never round an integer to f64.
        let ordering = match (a, b) {
            (Value::Float(x), Value::Float(y)) => x.partial_cmp(y),
            (Value::Float(x), _) if x.is_nan() => None,
            (_, Value::Float(y)) if y.is_nan() => None,
            (Value::Float(x), _) => Some(if x.is_sign_positive() {
                Ordering::Greater
            } else {
                Ordering::Less
            }),
            (_, Value::Float(y)) => Some(if y.is_sign_positive() {
                Ordering::Less
            } else {
                Ordering::Greater
            }),
            _ => unreachable!("nonfinite primitive number is a float"),
        };
        return Ok(ord(ordering));
    }
    let numeric =
        |v: &Value| plain(v) && !matches!(v, Value::Bool(_)) || matches!(v, Value::Expr(_));
    if numeric(a) && numeric(b) {
        // A native caller may own a non-global context. Construct the
        // relational alongside its expression operand, not in an unrelated
        // global arena (primitive operands are converted into that arena).
        let core = match (a, b) {
            (Value::Expr(e), _) | (_, Value::Expr(e)) => e.context(),
            _ => Context::global().clone(),
        };
        let expr = |v: &Value| -> Result<Expr> {
            match v {
                Value::Expr(e) => Ok(e.clone()),
                v => NativeHost.convert(&core, v),
            }
        };
        let (mut x, mut y) = (expr(a)?, expr(b)?);
        // A builtin numeric left operand returns NotImplemented for Basic;
        // its reflected rich comparison constructs the reversed Relational.
        let op = if plain(a) && matches!(b, Value::Expr(_)) {
            std::mem::swap(&mut x, &mut y);
            match op {
                "<" => ">",
                "<=" => ">=",
                ">" => "<",
                _ => "<=",
            }
        } else {
            op
        };
        let kind = match op {
            "<" => bela_core::Compound::StrictLessThan,
            "<=" => bela_core::Compound::LessThan,
            ">" => bela_core::Compound::StrictGreaterThan,
            _ => bela_core::Compound::GreaterThan,
        };
        return native_truthy(&Value::Expr(core.relational(kind, &x, &y)?));
    }
    Err(NativeError::Core(Error::Type(format!(
        "'{op}' not supported between instances of '{}' and '{}'",
        NativeHost.type_name(a),
        NativeHost.type_name(b)
    ))))
}

/// The native [`Host::items`]: dicts, lists and tuples (Python's and
/// SymPy's `Tuple`).
pub fn native_items(v: &Value) -> Option<Items> {
    Some(match v {
        Value::Bytes(b) => Items::Sequence(b.iter().map(|b| Value::int(i64::from(*b))).collect()),
        Value::Dict(kv) => Items::Mapping(kv.clone()),
        Value::List(xs) | Value::Tuple(xs) => Items::Sequence(xs.clone()),
        Value::Set(xs) => Items::Set(xs.clone()),
        Value::Expr(e) if matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _)) => {
            Items::Sequence(e.args().iter().cloned().map(Value::Expr).collect())
        }
        _ => return None,
    })
}

#[cfg(test)]
#[path = "protocols/exact_coefficient_equality_tests.rs"]
mod exact_coefficient_equality_tests;

pub fn compare_order(op: &str, o: Option<std::cmp::Ordering>) -> bool {
    use std::cmp::Ordering;

    match (op, o) {
        ("<", Some(o)) => o == Ordering::Less,
        ("<=", Some(o)) => o != Ordering::Greater,
        (">", Some(o)) => o == Ordering::Greater,
        (">=", Some(o)) => o != Ordering::Less,
        _ => false,
    }
}
