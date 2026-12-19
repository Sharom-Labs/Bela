//! The values operations take and return.
//!
//! A value is immutable. Python's built-in scalars keep their own kinds
//! (`Bool`, `Int`, `Float`, `Str`), distinct from SymPy numbers (which are
//! `Expr`), because SymPy distinguishes them: `rref` returns its pivots as
//! Python `int`s, `det` a SymPy `Integer`. Containers keep their Python
//! kind (`List` vs `Tuple`; a `Dict` keeps insertion order).
//!
//! `Foreign` is an object of the adapter's host runtime that has no native
//! value (a Python object without a SymPy counterpart, such as a user's
//! class or a NumPy array). Operations never inspect it; they pass it to
//! the [`Host`](crate::Host), which applies the host's own semantics
//! (SymPy's `sympify`, `bool()`, a method call). A host without such
//! objects (the C API) never produces one.

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex};

use bela_core::{Expr, Integer};

/// A value an operation takes or returns.
#[derive(Clone)]
pub enum Value {
    /// Python's `None`.
    None,
    /// The runtime's unsupported-operand singleton, not None or an error.
    NotImplemented,
    /// A Python `bool`.
    Bool(bool),
    /// A Python `int`.
    Int(Integer),
    /// A Python `float`.
    Float(f64),
    /// A Python `str`.
    Str(Arc<str>),
    /// A SymPy object (any `Basic`, including numbers and immutable matrices).
    Expr(Expr),
    /// A Python `list`.
    List(Vec<Value>),
    /// A Python `tuple`.
    Tuple(Vec<Value>),
    /// A Python `dict`, in insertion order.
    Dict(Vec<(Value, Value)>),
    /// A Python `set` (a result such as `atoms()`): distinct items, in the
    /// order the kernel produced them (Python's own order is its hashes').
    Set(Vec<Value>),
    /// A Python `frozenset` (`conjuncts`, `And.make_args`): distinct items,
    /// in the order the kernel produced them (for an `And`/`Or`, the
    /// iteration order of SymPy's `_argset`).
    FrozenSet(Vec<Value>),
    /// A SymPy class by name, as a type pattern (`e.atoms(Symbol)`): the
    /// native classes selected by the class-metadata owner. A host's own
    /// class objects stay [`Value::Foreign`] (the host tests instances).
    Class(Arc<str>),
    /// An actual retained class identity, distinct from a by-name type pattern.
    ClassIdentity(crate::class_identity::Class),
    /// A real function class, retaining head identity, arity, assumptions and callbacks.
    Function(bela_core::raw::FunctionRef),
    /// A named native default (`_iszero`), shown by name in signatures.
    Builtin(&'static str),
    /// A lazy sequence (SymPy returns a generator, as `e.series(n=None)`).
    /// Each `next()` runs the engine; the adapter exposes it as the host's
    /// iterator (Python's iterator protocol; a C iterator handle).
    Iter(Arc<Mutex<NativeIter>>),

    /// An object of the adapter's host runtime (see the module docs).
    Foreign(Arc<dyn Any + Send + Sync>),

    /// Immutable byte data, including embedded NULs and non-UTF-8 bytes.
    Bytes(Arc<[u8]>),
    /// Engine-owned random state; clones share the stream, not a snapshot.
    Random(crate::random::Stream),
    /// An engine-owned mutable object; clones retain the same identity/state.
    Shared(crate::shared::SharedObject),
    /// Runtime slice fields, retaining index-protocol objects without evaluation.
    Slice(Arc<crate::slice::Slice>),
    /// Qualified-class, named-field runtime codec.
    RuntimeObject(Arc<crate::runtime_object::RuntimeObject>),
    /// An immutable owner payload with a token-selected protocol descriptor.
    Payload(crate::payload::Payload),
}

/// The engine side of [`Value::Iter`]: the next item, or None at the end.
pub type NativeIter = Box<dyn FnMut() -> crate::Result<Option<Value>> + Send>;

impl Value {
    /// Python's `str(v)` of a native value (`repr` for container items),
    /// as SymPy's results print: `(Matrix([...]), (0, 1))`.
    pub fn py_str(&self) -> crate::Result<String> {
        if let Value::Expr(expression) = self
            && let Some(rendered) =
                crate::payload::legacy_expression_render(expression, crate::payload::Render::Str)
        {
            return rendered;
        }
        // A native class may define __str__ independently of __repr__.
        // Consume its existing registered special method; container items
        // continue to use py_repr below and must not take this path.
        if let Some(state) = crate::object::instance::of(self)
            && let crate::object::instance::Split::Native(_, spec, _) =
                crate::object::instance::split(&state)?
            && let Some(op) = crate::object::class::find_method(spec, "__str__")
        {
            let ctx = crate::protocols::native_ctx();
            return match crate::object::attr::invoke(&ctx, op, self.clone(), vec![])? {
                Value::Str(text) => Ok(text.to_string()),
                other => Err(bela_core::Error::Type(format!(
                    "__str__ returned non-string (type {})",
                    crate::Host::type_name(&crate::NativeHost, &other)
                ))
                .into()),
            };
        }
        // prep-N5: renderer selection is indexed by the existing kernel tag/head.
        if let Value::Expr(e) = self
            && let Some(text) = crate::registry::expression_text(e, crate::payload::Render::Str)?
        {
            return Ok(text);
        }
        if let Value::Expr(e) = self
            && let Some(text) =
                crate::runtime_services::special_expression_text(e, crate::payload::Render::Str)?
        {
            return Ok(text);
        }
        match self {
            Value::Payload(payload) => {
                return (payload.descriptor().spec().legacy_render)(
                    payload,
                    crate::payload::Render::Str,
                );
            }
            Value::Str(s) => return Ok(s.to_string()),
            Value::RuntimeObject(o) if o.text.is_some() => return Ok(o.text.clone().unwrap()),

            Value::Shared(o) => {
                if let Some(facts) = o.protocols().and_then(|protocols| protocols.full) {
                    return (facts.protocols.render)(
                        o,
                        &crate::protocols::native_ctx(),
                        crate::payload::Render::Str,
                    );
                }
                ()
            }
            _ => (),
        };
        self.py_repr()
    }

    /// Python's `repr(v)` of a native value.
    pub fn py_repr(&self) -> crate::Result<String> {
        if let Value::Expr(expression) = self
            && let Some(rendered) =
                crate::payload::legacy_expression_render(expression, crate::payload::Render::Repr)
        {
            return rendered;
        }
        // Contract A1: an opted-in payload's protocol table first; every
        // other value keeps the per-kind arms below.
        if let Value::Shared(o) = self
            && let Some(repr) = o.protocols().and_then(|p| p.repr)
        {
            return repr(o, &crate::protocols::native_ctx());
        }
        if let Value::Expr(e) = self
            && let Some(text) = crate::registry::expression_text(e, crate::payload::Render::Repr)?
        {
            return Ok(text);
        }
        if let Value::Expr(e) = self
            && let Some(text) =
                crate::runtime_services::special_expression_text(e, crate::payload::Render::Repr)?
        {
            return Ok(text);
        }
        let items = |xs: &[Value]| -> crate::Result<Vec<String>> {
            xs.iter().map(Value::py_repr).collect()
        };
        Ok(match self {
            Value::None => "None".into(),
            Value::NotImplemented => "NotImplemented".into(),
            Value::Bool(b) => if *b { "True" } else { "False" }.into(),
            Value::Int(i) => i.to_string(),
            Value::Float(x) if x.is_nan() => "nan".into(),
            Value::Float(x) => format!("{x:?}"),
            Value::Str(s) => str_repr(s),
            Value::Expr(e) => {
                if let Some(render) = crate::registry::expression_repr(e) {
                    render(e)?
                } else {
                    bela_core::display::to_str_checked(e)?
                }
            }
            Value::List(xs) => format!("[{}]", items(xs)?.join(", ")),
            Value::Tuple(xs) if xs.len() == 1 => format!("({},)", xs[0].py_repr()?),
            Value::Tuple(xs) => format!("({})", items(xs)?.join(", ")),
            Value::Dict(kv) => {
                let parts = kv
                    .iter()
                    .map(|(k, v)| Ok(format!("{}: {}", k.py_repr()?, v.py_repr()?)))
                    .collect::<crate::Result<Vec<_>>>()?;
                format!("{{{}}}", parts.join(", "))
            }
            // Python prints a set in hash order, which a native set does
            // not have: sorted by text, so the printed form is stable.
            Value::Set(xs) if xs.is_empty() => "set()".into(),
            Value::Set(xs) => {
                let mut parts = items(xs)?;
                parts.sort();
                format!("{{{}}}", parts.join(", "))
            }
            Value::FrozenSet(xs) if xs.is_empty() => "frozenset()".into(),
            Value::FrozenSet(xs) => {
                let mut parts = items(xs)?;
                parts.sort();
                format!("frozenset({{{}}})", parts.join(", "))
            }
            // A function class prints as its name (`str(asin)`).
            Value::Function(f) => f.name().into(),
            Value::Class(n) if bela_core::Func::from_name(n).is_some() => n.to_string(),
            Value::Class(n) => format!("<class '{}'>", n.strip_prefix("builtins.").unwrap_or(n)),
            Value::ClassIdentity(class) => {
                let info = class.info()?;
                if info.module.is_empty() || info.module.as_ref() == "builtins" {
                    format!("<class '{}'>", info.qualname)
                } else {
                    format!("<class '{}.{}'>", info.module, info.qualname)
                }
            }

            Value::Builtin(n) => format!("<function {n}>"),
            Value::Iter(_) => "<generator object>".into(),

            Value::Bytes(b) => crate::random::bytes_repr(b),
            Value::Random(_) => "<random stream>".into(),
            // Every engine payload answers through its protocol table
            // (above, `crate::payloads`); only the generic text is left.
            Value::Shared(o) => format!("<shared {}>", o.kind()),
            Value::RuntimeObject(o) => o.py_repr()?,
            Value::Slice(s) => format!(
                "slice({}, {}, {})",
                s.start.py_repr()?,
                s.stop.py_repr()?,
                s.step.py_repr()?
            ),
            Value::Payload(payload) => {
                (payload.descriptor().spec().legacy_render)(payload, crate::payload::Render::Repr)?
            }
            Value::Foreign(_) => "<foreign object>".into(),
        })
    }

    /// The expression of an expression or poly value (a poly's node).
    pub fn to_expr(&self) -> Option<Expr> {
        if let Value::Payload(payload) = self {
            return (payload.descriptor().spec().legacy_expr)(payload);
        }
        if let Value::Shared(o) = self
            && let Some(project) = o.protocols().and_then(|p| p.to_expr)
        {
            return project(o, &crate::protocols::native_ctx()).ok().flatten();
        }
        match self {
            Value::Expr(e) => Some(e.clone()),

            _ => None,
        }
    }

    /// A lazy sequence from its `next` function.
    pub fn iter(next: impl FnMut() -> crate::Result<Option<Value>> + Send + 'static) -> Value {
        Value::Iter(Arc::new(Mutex::new(Box::new(next))))
    }
}

/// Python's `repr` of a `str`: single quotes unless the text holds one and
/// no double quote; backslashes, the quote and control characters escaped.
fn str_repr(s: &str) -> String {
    // Use the engine's versioned Unicode repr rather than an ASCII-only copy.
    bela_core::display::py_str_repr(s)
}

impl Value {
    #[inline]
    pub fn str(s: &str) -> Value {
        Value::Str(Arc::from(s))
    }

    #[inline]
    pub fn int(i: i64) -> Value {
        Value::Int(Integer::from(i))
    }

    /// An `int` of a `u64`.
    #[inline]
    pub fn int_u64(i: u64) -> Value {
        Value::Int(match i64::try_from(i) {
            Ok(i) => Integer::Small(i),
            Err(_) => Integer::from_big(num_bigint::BigInt::from(i)),
        })
    }

    #[inline]
    pub fn is_none(&self) -> bool {
        matches!(self, Value::None)
    }

    /// The expression, if this is one.
    #[inline]
    pub fn as_expr(&self) -> Option<&Expr> {
        match self {
            Value::Expr(e) => Some(e),
            _ => None,
        }
    }

    /// Python's type name of a native value (`type(v).__name__`); `None`
    /// for an expression or foreign object, whose class the host knows.
    pub fn builtin_type_name(&self) -> Option<&'static str> {
        Some(match self {
            Value::None => "NoneType",
            Value::NotImplemented => "NotImplementedType",
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Str(_) => "str",
            Value::Bytes(_) => "bytes",
            Value::Random(_) => "RandomStream",
            Value::Shared(o) => o.kind(),
            Value::Slice(_) => "slice",
            Value::RuntimeObject(_) => "runtime object",
            Value::Payload(payload) => {
                return (payload.descriptor().spec().legacy_type_name)(payload);
            }
            Value::List(_) => "list",
            Value::Tuple(_) => "tuple",
            Value::Dict(_) => "dict",
            Value::Set(_) => "set",
            Value::FrozenSet(_) => "frozenset",
            Value::Class(_) | Value::ClassIdentity(_) | Value::Function(_) => "type",
            Value::Builtin(_) => "function",
            Value::Iter(_) => "generator",

            Value::Expr(_) | Value::Foreign(_) => return None,
        })
    }
}

/// Canonical Python classes of native domain values (not their element dtype).

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::None => f.write_str("None"),
            Value::NotImplemented => f.write_str("NotImplemented"),
            Value::Bool(b) => write!(f, "{}", if *b { "True" } else { "False" }),
            Value::Int(i) => write!(f, "{i}"),
            Value::Float(x) if x.is_nan() => f.write_str("nan"),
            Value::Float(x) => write!(f, "{x:?}"),
            Value::Str(s) => write!(f, "{s:?}"),
            Value::Expr(e) => write!(f, "{e}"),
            Value::List(v) => f.debug_list().entries(v).finish(),
            Value::Tuple(v) => {
                let mut t = f.debug_tuple("");
                for x in v {
                    t.field(x);
                }
                t.finish()
            }
            Value::Dict(v) => f
                .debug_map()
                .entries(v.iter().map(|(k, x)| (k, x)))
                .finish(),
            Value::Set(v) => f.debug_set().entries(v).finish(),
            Value::FrozenSet(v) => {
                f.write_str("frozenset(")?;
                f.debug_set().entries(v).finish()?;
                f.write_str(")")
            }
            Value::Class(n) => write!(f, "<class {n}>"),
            Value::ClassIdentity(class) => class.fmt(f),
            Value::Function(h) => h.fmt(f),

            Value::Bytes(b) => f.write_str(&crate::random::bytes_repr(b)),
            Value::Random(_) => f.write_str("<random stream>"),
            Value::Shared(o) => o.fmt(f),
            Value::Slice(s) => s.fmt(f),
            Value::RuntimeObject(o) => o.fmt(f),
            Value::Payload(payload) => (payload.descriptor().spec().debug)(payload, f),
            Value::Builtin(n) => f.write_str(n),
            Value::Iter(_) => f.write_str("<generator>"),

            Value::Foreign(_) => f.write_str("<foreign>"),
        }
    }
}

#[cfg(test)]
#[path = "value/tests.rs"]
mod tests;

impl Value {
    #[inline]
    pub fn is_retained_expression(&self) -> bool {
        matches!(self, Value::Payload(p) if p.descriptor().spec().protocols.flags.contains(crate::payload::ValueFlags::RETAINED_EXPRESSION))
    }
}

impl Value {
    #[inline]
    pub fn as_int(&self) -> Option<&bela_core::Integer> {
        if let Value::Int(n) = self {
            Some(n)
        } else {
            None
        }
    }
    #[inline]
    pub fn as_str(&self) -> Option<&str> {
        if let Value::Str(s) = self {
            Some(s)
        } else {
            None
        }
    }
}
