//! Native scalar conversion, sympification and truth testing.

use crate::error::{NativeError, Result};
use crate::value::Value;
use bela_core::{Context, Error, Expr, Integer, Node, Special};

pub fn int_type_error(type_name: &str) -> NativeError {
    NativeError::Core(Error::Type(format!(
        "int() argument must be a string, a bytes-like object or a real number, not '{type_name}'"
    )))
}

/// Python's `int(s)` of a string in base 10: surrounding whitespace, an
/// optional sign, digits with single underscores between them.
pub fn int_literal(s: &str) -> Option<Integer> {
    let t = s.trim();
    let (neg, digits) = match t.as_bytes().first()? {
        b'-' => (true, &t[1..]),
        b'+' => (false, &t[1..]),
        _ => (false, t),
    };
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
        || !digits.chars().all(|c| c.is_ascii_digit() || c == '_')
    {
        return None;
    }
    let clean: String = digits.chars().filter(|c| *c != '_').collect();
    let n: num_bigint::BigInt = clean.parse().ok()?;
    Some(Integer::from_big(if neg { -n } else { n }))
}

/// Python's `int(x)` of a float: truncated towards zero.
pub fn float_int(x: f64) -> Result<Integer> {
    use num_traits::FromPrimitive;
    if x.is_nan() {
        return Err(NativeError::Core(Error::InvalidArgument(
            "cannot convert float NaN to integer".into(),
        )));
    }
    num_bigint::BigInt::from_f64(x.trunc())
        .map(Integer::from_big)
        .ok_or_else(|| {
            NativeError::Core(Error::Overflow(
                "cannot convert float infinity to integer".into(),
            ))
        })
}

/// The native conversion of a value to an expression (no parsing).
pub fn native_convert(ctx: &Context, v: &Value) -> Option<Expr> {
    if let Value::Payload(payload) = v {
        if let Some(protocol) = legacy_conversion(payload) {
            return (protocol.convert)(payload, ctx);
        }
    } else if matches!(v, Value::RuntimeObject(_)) {
        for protocol in legacy_conversion_services() {
            if let Some(expression) = (protocol.runtime_object)(v, ctx) {
                return Some(expression);
            }
        }
    }

    Some(match v {
        Value::Expr(e) => e.clone(),

        Value::Int(i) => ctx.integer(i.clone()),
        Value::Float(x) => ctx.float(*x),

        Value::Shared(_) => return v.to_expr(),
        _ => return None,
    })
}

/// A parsed expression as the Python value `sympify` returns: a tuple
/// is a Python `tuple` (of expressions), `True`/`False` Python bools.
pub fn python_value(e: Expr) -> Value {
    match e.node() {
        Node::Compound(bela_core::Compound::Tuple, items) => {
            Value::Tuple(items.iter().cloned().map(python_value).collect())
        }
        Node::Special(Special::True) => Value::Bool(true),
        Node::Special(Special::False) => Value::Bool(false),
        _ => Value::Expr(e),
    }
}

/// Typed string sympification, including Python literal containers.
pub fn string_value(ctx: &Context, source: &str) -> Result<Value> {
    (crate::runtime_services::parsing().string_value)(ctx, source)
}

/// The native `sympify`: numbers, strings (parsed with SymPy's grammar),
/// booleans, and tuples/lists (as SymPy `Tuple`s).
pub fn native_sympify(ctx: &Context, v: &Value) -> Result<Expr> {
    if let Value::Payload(payload) = v {
        if let Some(protocol) = legacy_conversion(payload) {
            return (protocol.sympify)(payload, ctx);
        }
    }

    if let Value::Expr(e) = v {
        return ctx.import(e).map_err(NativeError::from);
    }
    // ExpressionDomain.Expression is CantSympify; extracting its coefficient
    // for domain arithmetic is not permission for public sympify to accept it.
    if let Some(e) = native_convert(ctx, v) {
        return ctx.import(&e).map_err(NativeError::from);
    }
    match v {
        Value::Bool(b) => Ok(ctx.special(if *b { Special::True } else { Special::False })),
        Value::Str(s) => (crate::runtime_services::parsing().expression)(ctx, s),
        Value::Tuple(xs) | Value::List(xs) => {
            let items = xs
                .iter()
                .map(|x| native_sympify(ctx, x))
                .collect::<Result<Vec<_>>>()?;
            Ok(ctx.tuple(&items)?)
        }

        Value::None => Err(NativeError::Core(Error::SympifyType("NoneType"))),
        Value::NotImplemented => Err(NativeError::Core(Error::SympifyType("NotImplementedType"))),
        // `sympify(dict)`: SymPy's registered converter `Dict(*d.items())`.
        Value::Dict(kv) => {
            let pairs = kv
                .iter()
                .map(|(k, x)| Ok((native_sympify(ctx, k)?, native_sympify(ctx, x)?)))
                .collect::<Result<Vec<_>>>()?;
            (crate::runtime_services::dictionary_expression().construct)(ctx, pairs)
        }
        // `sympify(set)`: a `FiniteSet` of the sympified items.
        Value::Set(xs) | Value::FrozenSet(xs) => {
            let items = xs
                .iter()
                .map(|x| native_sympify(ctx, x))
                .collect::<Result<Vec<_>>>()?;
            Ok(ctx.finite_set(items, true)?)
        }
        Value::Bytes(_) => Err(NativeError::Sympify {
            value: v.clone(),
            message: v.py_repr()?,
        }),
        Value::Random(_) => Err(Error::SympifyType("sympy_bela._sympy_bela.RandomStream").into()),
        Value::Shared(o) => Err(Error::SympifyType(o.kind()).into()),
        Value::RuntimeObject(_) => Err(Error::SympifyType("runtime object").into()),
        Value::Slice(_) => Err(Error::SympifyType("slice").into()),
        Value::Function(f) => Ok(bela_core::raw::function_class(ctx, f)),
        Value::Class(_) | Value::ClassIdentity(_) => {
            Err(NativeError::Core(Error::SympifyType("type")))
        }

        Value::Payload(payload) => {
            let spec = payload.descriptor().spec();
            (spec.context)(payload, ctx)?;
            (spec.protocols.to_expr)(payload, &crate::Ctx::new(ctx, &crate::NativeHost))?
                .ok_or_else(|| Error::SympifyType((spec.protocols.type_name)(payload)).into())
        }

        Value::Builtin(_) | Value::Foreign(_) => {
            Err(NativeError::Core(Error::SympifyType("function")))
        }
        Value::Iter(_) => Err(NativeError::Core(Error::SympifyType("generator"))),

        Value::Expr(_) | Value::Int(_) | Value::Float(_) => {
            unreachable!("converted above")
        }
    }
}

const RELATIONALS: &[&str] = &[
    "Equality",
    "Unequality",
    "StrictLessThan",
    "LessThan",
    "StrictGreaterThan",
    "GreaterThan",
];

/// The native `float(v)` of a number (None for other values).
pub fn native_float(v: &Value) -> Option<f64> {
    match v {
        Value::Float(x) => Some(*x),
        Value::Int(i) => Some(i.to_f64()),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::Expr(e) => e.as_number().map(|n| n.to_f64()),
        _ => None,
    }
}

/// The native `bool(v)`.
pub fn native_truthy(v: &Value) -> Result<bool> {
    Ok(match v {
        Value::None => false,
        Value::NotImplemented => {
            return Err(NativeError::Core(Error::Type(
                "NotImplemented should not be used in a boolean context".into(),
            )));
        }
        Value::Bool(b) => *b,
        Value::Int(i) => i.to_i64() != Some(0),
        Value::Float(x) => *x != 0.0,
        Value::Str(s) => !s.is_empty(),
        Value::Bytes(b) => !b.is_empty(),
        Value::Random(_) => true,
        Value::Payload(payload) => payload
            .descriptor()
            .spec()
            .legacy_truth
            .map_or(Ok(true), |truth| truth(payload))?,
        Value::List(v) | Value::Tuple(v) => !v.is_empty(),
        Value::Dict(v) => !v.is_empty(),
        Value::Set(v) | Value::FrozenSet(v) => !v.is_empty(),

        Value::Class(_) | Value::ClassIdentity(_) => true,
        Value::Expr(e) => {
            if let Some(truth) = crate::payload::truth(&crate::protocols::native_ctx(), v) {
                truth?
            } else {
                match e.node() {
                    Node::Special(s) if s.is_boolean() => *s == Special::True,
                    Node::Compound(bela_core::Compound::Tuple, items) => !items.is_empty(),
                    _ => match e.as_number() {
                        Some(n) => !n.is_zero(),
                        None if RELATIONALS.contains(&bela_core::order::class_name(e)) => {
                            return Err(NativeError::Core(Error::RelationalTruth(e.clone())));
                        }
                        None => true,
                    },
                }
            }
        }

        Value::Shared(o) => {
            if let Some(truth) =
                crate::object::slot::native_truth(&crate::protocols::native_ctx(), v)?
            {
                return Ok(truth);
            }

            {
                if let crate::payload::Attempt::Handled(Value::Bool(truth)) =
                    crate::context::host::value_service(
                        &crate::NativeHost,
                        v,
                        "truthy_shared",
                        &[],
                    )?
                {
                    return Ok(truth);
                }
                {
                    if let Some(truth) = o
                        .protocols()
                        .and_then(|protocols| protocols.full)
                        .and_then(|facts| facts.protocols.truth)
                    {
                        truth(o, &crate::protocols::native_ctx())?
                    } else {
                        true
                    }
                }
            }
        }

        Value::Builtin(_)
        | Value::Function(_)
        | Value::Foreign(_)
        | Value::Iter(_)
        | Value::Slice(_)
        | Value::RuntimeObject(_) => true,
    })
}

/// `sympify` rebuilds a builtin list as a fresh mutable list, not a symbolic
/// Tuple. In particular a Basic constructor can retain that raw list argument.
pub fn sympify_list<H: super::Host + ?Sized>(
    host: &H,
    ctx: &Context,
    value: &Value,
    opts: &super::SympifyOptions,
    depth: usize,
) -> Result<Option<Value>> {
    let values = match value {
        Value::List(items) => items.clone(),
        value => match crate::object::list::of(value) {
            Some(state) => crate::object::list::items(&state)?,
            None => return Ok(None),
        },
    };
    if depth >= 256 {
        return Err(Error::Recursion("maximum recursion depth exceeded".into()).into());
    }
    let values = values
        .iter()
        .map(|value| {
            if let Some(list) = sympify_list(host, ctx, value, opts, depth + 1)? {
                Ok(list)
            } else {
                host.sympify_with(ctx, value, opts)
            }
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(Value::Shared(
        crate::object::list::new(values).object(),
    )))
}

/// Immutable context-free conversion compatibility, selected by an explicit
/// owner descriptor. This index contains metadata only, never runtime values.
pub struct LegacyConversions {
    pub descriptors: &'static [fn() -> &'static crate::payload::PayloadDescriptor],
    pub convert: fn(&crate::payload::Payload, &Context) -> Option<Expr>,
    pub sympify: fn(&crate::payload::Payload, &Context) -> Result<Expr>,
    pub runtime_object: fn(&Value, &Context) -> Option<Expr>,
}
fn legacy_conversion_services() -> &'static [&'static LegacyConversions] {
    static SERVICES: std::sync::OnceLock<Vec<&'static LegacyConversions>> =
        std::sync::OnceLock::new();
    SERVICES.get_or_init(|| crate::registry::services::<LegacyConversions>().collect())
}
fn legacy_conversion(payload: &crate::payload::Payload) -> Option<&'static LegacyConversions> {
    static INDEX: std::sync::OnceLock<
        std::collections::HashMap<usize, &'static LegacyConversions>,
    > = std::sync::OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = std::collections::HashMap::new();
            for protocol in legacy_conversion_services() {
                for descriptor in protocol.descriptors {
                    assert!(
                        index
                            .insert(descriptor() as *const _ as usize, *protocol)
                            .is_none(),
                        "duplicate owner conversion descriptor"
                    );
                }
            }
            index
        })
        .get(&(payload.descriptor() as *const _ as usize))
        .copied()
}
