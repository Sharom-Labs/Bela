//! Read-only protocols for transported mapping snapshots, not mutable dicts.
use crate::objects::{Value, indexing};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Number, Result};

fn key(value: &Value) -> Result<()> {
    key_part(value, &value.type_name()?)
}
fn key_part(value: &Value, outer: &str) -> Result<()> {
    match value {
        Value::List(_)
        | Value::Dict(_)
        | Value::DefaultIntDict(_)
        | Value::Set(_)
        | Value::Array(_)
        | Value::Matrix(_) => {
            return Err(Error::Type(format!(
                "cannot use '{}' as a dict key (unhashable type: '{}')",
                outer,
                value.type_name()?
            )));
        }
        Value::Tuple(v) | Value::SymbolicTuple(v) => {
            for v in v {
                key_part(v, outer)?;
            }
        }
        Value::Slice(v) => {
            for v in v.iter() {
                key_part(v, outer)?;
            }
        }
        Value::Float(n) if n.is_nan() => {
            return Err(Error::Unsupported(
                "mapping NaN key identity is not implemented".into(),
            ));
        }
        Value::Complex(n) if n.re.is_nan() || n.im.is_nan() => {
            return Err(Error::Unsupported(
                "mapping NaN key identity is not implemented".into(),
            ));
        }
        Value::Expr(e) if matches!(e.node(), crate::Node::Compound(crate::Compound::Tuple, _)) => {
            for item in e.args() {
                key_part(&Value::expression(item.clone()), outer)?;
            }
        }
        Value::None
        | Value::Bool(_)
        | Value::Int(_)
        | Value::BigInt(_)
        | Value::Float(_)
        | Value::Complex(_)
        | Value::Str(_)
        | Value::Expr(_) => {}
        _ => {
            return Err(Error::Unsupported(
                "mapping key class needs native hash/equality protocols".into(),
            ));
        }
    }
    Ok(())
}
// Symbolic numbers do not share builtin numeric equality indiscriminately.
// E.g. Integer(1) != 1.0, Rational(1,2) != 0.5, while Float(0.5) == 0.5
// only at the builtin float's precision. Complex zero sympifies to Integer(0).
fn numeric_key(number: &Number, other: &Value) -> Option<bool> {
    if matches!(other, Value::Expr(_)) {
        return None;
    }
    Some(match (number, other) {
        (Number::Integer(n), Value::Int(_) | Value::BigInt(_) | Value::Bool(_)) => {
            indexing::integer(other).is_ok_and(|m| n.to_big() == m)
        }
        (Number::Integer(n), Value::Complex(m)) => n.is_zero() && m.re == 0.0 && m.im == 0.0,
        (Number::Float(n), Value::Float(m)) => {
            crate::number::Float::new(*m).is_some_and(|m| n == &m)
        }
        _ => false,
    })
}
pub(in crate::objects) fn equal(c: &Context, a: &Value, b: &Value) -> Result<bool> {
    if let (Value::Array(a), Value::Array(b)) = (a, b)
        && std::sync::Arc::ptr_eq(a, b)
    {
        return Ok(true);
    }
    if let (Value::Matrix(a), Value::Matrix(b)) = (a, b)
        && std::sync::Arc::ptr_eq(a, b)
    {
        return Ok(true);
    }
    // Containers use the same native array/matrix equality paths as direct
    // methods, including dense/sparse and mutable/immutable comparisons.
    for (receiver, other) in [(a, b), (b, a)] {
        let result = match receiver {
            Value::Array(array) => Some(crate::objects::array_methods::mutable_method(
                c,
                array,
                "__eq__",
                std::slice::from_ref(other),
                &[],
            )?),
            Value::Expr(e) if bela_tensor::array::expr::is_array(e) => {
                crate::objects::array_methods::method(
                    c,
                    e,
                    "__eq__",
                    std::slice::from_ref(other),
                    &[],
                )?
            }
            _ => None,
        };
        if let Some(Value::Bool(equal)) = result {
            return Ok(equal);
        }
        if let Some(result) = crate::objects::matrix_methods::comparison(
            c,
            receiver,
            "__eq__",
            std::slice::from_ref(other),
            &[],
        )? {
            return Ok(matches!(result, Value::Bool(true)));
        }
    }
    if let Value::Expr(e) = a
        && let Some(n) = e.as_number()
        && let Some(equal) = numeric_key(n, b)
    {
        if !matches!(n, Number::Float(_)) {
            numeric_operand(c, b)?;
        }
        return Ok(equal);
    }
    if let Value::Expr(e) = b
        && let Some(n) = e.as_number()
        && let Some(equal) = numeric_key(n, a)
    {
        if !matches!(n, Number::Float(_)) {
            numeric_operand(c, a)?;
        }
        return Ok(equal);
    }
    if let Value::Expr(e) = a
        && matches!(e.node(), crate::Node::Compound(crate::Compound::Tuple, _))
    {
        return equal(
            c,
            &Value::SymbolicTuple(e.args().iter().cloned().map(Value::expression).collect()),
            b,
        );
    }
    if let Value::Expr(e) = b
        && matches!(e.node(), crate::Node::Compound(crate::Compound::Tuple, _))
    {
        return equal(
            c,
            a,
            &Value::SymbolicTuple(e.args().iter().cloned().map(Value::expression).collect()),
        );
    }
    Ok(match (a, b) {
        // Sequence rich comparison recognizes retained object identity before
        // invoking equality, including stateful objects and host callables.
        (Value::Callable(a), Value::Callable(b)) if std::sync::Arc::ptr_eq(a, b) => true,
        (Value::Matrix(a), Value::Matrix(b)) if std::sync::Arc::ptr_eq(a, b) => true,
        (Value::Array(a), Value::Array(b)) if std::sync::Arc::ptr_eq(a, b) => true,
        (Value::Object(a), Value::Object(b)) if std::sync::Arc::ptr_eq(a, b) => true,
        (Value::Iterator(a), Value::Iterator(b)) if std::sync::Arc::ptr_eq(a, b) => true,
        (Value::KnowledgeBase(a), Value::KnowledgeBase(b)) if std::sync::Arc::ptr_eq(a, b) => true,
        (Value::None, Value::None) | (Value::NotImplemented, Value::NotImplemented) => true,
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Expr(a), Value::Expr(b)) => a == b,
        (Value::Expr(e), Value::Bool(b)) | (Value::Bool(b), Value::Expr(e)) => matches!(
            (e.node(), b),
            (crate::Node::Special(crate::Special::True), true)
                | (crate::Node::Special(crate::Special::False), false)
        ),
        (Value::Complex(n), other) | (other, Value::Complex(n)) => matches!(
            crate::objects::builtin_complex::method(
                *n,
                "__eq__",
                std::slice::from_ref(other),
                &[]
            )?,
            Value::Bool(true)
        ),
        (Value::Float(n), other) | (other, Value::Float(n)) => matches!(
            crate::objects::builtin_float::method(*n, "__eq__", std::slice::from_ref(other), &[])?,
            Value::Bool(true)
        ),
        (Value::Dict(a) | Value::DefaultIntDict(a), Value::Dict(b) | Value::DefaultIntDict(b)) => {
            mappings_equal(c, a, b)?
        }
        // Lists reject unequal lengths immediately; tuples compare the common
        // prefix first, even for equality and inequality.
        (Value::List(a), Value::List(b)) if a.len() != b.len() => false,
        (Value::List(a), Value::List(b))
        | (Value::Tuple(a) | Value::SymbolicTuple(a), Value::Tuple(b) | Value::SymbolicTuple(b)) => {
            let mut result = true;
            for (a, b) in a.iter().zip(b) {
                if !equal(c, a, b)? {
                    result = false;
                    break;
                }
            }
            result && a.len() == b.len()
        }
        (Value::Slice(a), Value::Slice(b)) => {
            let mut result = true;
            for (a, b) in a.iter().zip(b.iter()) {
                if !equal(c, a, b)? {
                    result = false;
                    break;
                }
            }
            result
        }
        _ => match (indexing::integer(a), indexing::integer(b)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        },
    })
}
fn numeric_operand(c: &Context, value: &Value) -> Result<()> {
    if matches!(
        value,
        Value::Dict(_) | Value::DefaultIntDict(_) | Value::Tuple(_)
    ) {
        // Rational/Integer equality attempts strict sympification. A failed
        // conversion is declined, but converter TypeErrors (e.g. unhashable
        // Dict cells) must escape rather than silently becoming inequality.
        if let Err(error @ Error::Type(_)) = crate::objects::tuples::symbolic(c, value) {
            return Err(error);
        }
    }
    Ok(())
}

fn mappings_equal(c: &Context, a: &[(Value, Value)], b: &[(Value, Value)]) -> Result<bool> {
    if a.len() != b.len() {
        return Ok(false);
    }
    for (candidate, value) in a {
        key(candidate)?;
        let mut found = false;
        for (other, other_value) in b.iter().rev() {
            key(other)?;
            if equal(c, candidate, other)? {
                if !equal(c, value, other_value)? {
                    return Ok(false);
                }
                found = true;
                break;
            }
        }
        if !found {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Builtin rich-comparison slots are positional-only and decline other classes.
pub(in crate::objects) fn comparison_args(
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<()> {
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "wrapper {name}() takes no keyword arguments"
        )));
    }
    if args.len() != 1 {
        return Err(Error::Type(format!(
            "expected 1 argument, got {}",
            args.len()
        )));
    }
    Ok(())
}

fn key_repr(value: &Value) -> Result<String> {
    Ok(match value {
        Value::Expr(e) => crate::display::StrPrinter::new(crate::display::StrSettings {
            full_prec: Some(true),
            str_repr: true,
            ..Default::default()
        })
        .print_checked_at(e, 0, false)?,
        Value::Tuple(values) | Value::SymbolicTuple(values) => {
            let parts = values.iter().map(key_repr).collect::<Result<Vec<_>>>()?;
            format!(
                "({}{})",
                parts.join(", "),
                if values.len() == 1 { "," } else { "" }
            )
        }
        Value::Slice(bounds) => format!(
            "slice({}, {}, {})",
            key_repr(&bounds[0])?,
            key_repr(&bounds[1])?,
            key_repr(&bounds[2])?
        ),
        _ => indexing::repr(value)?,
    })
}
pub(in crate::objects) fn method(
    c: &Context,
    receiver: &Value,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    let (pairs, default) = match receiver {
        Value::Dict(pairs) => (pairs, false),
        Value::DefaultIntDict(pairs) => (pairs, true),
        _ => return Ok(None),
    };
    if matches!(name, "__eq__" | "__ne__") {
        comparison_args(name, args, kw)?;
        let other = match &args[0] {
            Value::Dict(v) | Value::DefaultIntDict(v) => v,
            _ => return Ok(Some(Value::NotImplemented)),
        };
        let equal = mappings_equal(c, pairs, other)?;
        return Ok(Some(Value::Bool(if name == "__ne__" {
            !equal
        } else {
            equal
        })));
    }
    if !matches!(name, "__len__" | "__getitem__" | "__contains__" | "get") {
        return Ok(None);
    }
    let kind = if default { "defaultdict" } else { "dict" };
    if !kw.is_empty() {
        return Err(Error::Type(if name == "__len__" {
            "wrapper __len__() takes no keyword arguments".into()
        } else {
            format!("{kind}.{name}() takes no keyword arguments")
        }));
    }
    if name == "__len__" {
        if !args.is_empty() {
            return Err(Error::Type(format!(
                "expected 0 arguments, got {}",
                args.len()
            )));
        }
        return Ok(Some(Value::integer(pairs.len().into())));
    }
    if name == "get" {
        if args.is_empty() {
            return Err(Error::Type(
                "get expected at least 1 argument, got 0".into(),
            ));
        }
        if args.len() > 2 {
            return Err(Error::Type(format!(
                "get expected at most 2 arguments, got {}",
                args.len()
            )));
        }
    } else if args.len() != 1 {
        return Err(Error::Type(format!(
            "{kind}.{name}() takes exactly one argument ({} given)",
            args.len()
        )));
    }
    key(&args[0])?;
    for (candidate, value) in pairs.iter().rev() {
        key(candidate)?;
        if equal(c, candidate, &args[0])? {
            return Ok(Some(if name == "__contains__" {
                Value::Bool(true)
            } else {
                value.clone()
            }));
        }
    }
    Ok(Some(match name {
        "__contains__" => Value::Bool(false),
        "get" => args.get(1).cloned().unwrap_or(Value::None),
        _ if default => {
            return Err(Error::Unsupported(
                "defaultdict missing-key insertion needs mutable mapping state".into(),
            ));
        }
        _ => return Err(Error::Key(key_repr(&args[0])?)),
    }))
}
