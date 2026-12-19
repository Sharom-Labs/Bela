//! Dictionary keys of engine containers (contract A2.4).
//!
//! A Native store holds only *export-safe* keys: values whose Python
//! counterparts hash and compare without running user code, so exporting a
//! dict to Python never replays a user `__hash__`/`__eq__`. Any other
//! operand makes a runtime first export the container and run the one
//! operation on the real dict; natively (no runtime) it uses the engine's
//! SymPy-compatible hash and equality.
use crate::{Result, Value};
use bela_core::Error;

/// The closed recursive whitelist: exact `None`, `bool`, `int`, non-NaN
/// `float`, `str`, `bytes`, and tuples of these at every depth.
pub fn export_safe(value: &Value) -> bool {
    match value {
        Value::None | Value::Bool(_) | Value::Int(_) | Value::Str(_) | Value::Bytes(_) => true,
        Value::Float(x) => !x.is_nan(),
        Value::Tuple(items) => items.iter().all(export_safe),
        _ => false,
    }
}

/// Whether a key of a natively created dict (or element of a native set)
/// may be published to a runtime (contract A2.4, decision G12): an
/// export-safe value, or an engine expression whose runtime class hashes and
/// compares natively (any node but a runtime-defined class: no `Opaque` or
/// undefined-function head at the top, whose Python class a caller defines),
/// and tuples of these. Building the runtime dict then runs only the
/// engine's own `__hash__`/`__eq__`, never user code.
pub fn publishable(value: &Value) -> bool {
    match value {
        Value::Tuple(items) => items.iter().all(publishable),
        Value::Expr(e) => !matches!(
            e.node(),
            bela_core::Node::Opaque(..) | bela_core::Node::Apply(..)
        ),
        // A function class (`{besselj: ...}`, G19): published when the
        // runtime proves, before insertion, that its class object is
        // canonical and its metaclass hashes and compares as `type` does
        // (`Builder::native_key`).
        Value::Function(_) => true,
        v => export_safe(v),
    }
}

/// The native hash of a key: Python's numeric hash for numbers (so equal
/// numbers collide as `1 == 1.0 == True` do), the engine hash otherwise.
/// Containers are unhashable, with CPython's message.
pub fn hash(value: &Value) -> Result<i64> {
    if let Some(state) = super::instance::of(value)
        && let super::instance::Split::Hosted(view) = super::instance::split(&state)?
    {
        // `split` releases the store lock before entering the owning runtime.
        return view.hash_key();
    }
    // A registered `__hash__` along the native MRO (contract A2.4, content
    // keys): the class's own hash, run natively with no lock held.
    if let Some(op) = native_spec(value).and_then(|s| super::class::find_method(s, "__hash__")) {
        let c = crate::protocols::native_ctx();
        return hash_result(&super::attr::invoke(&c, op, value.clone(), vec![])?);
    }
    if let Some(result) = crate::payload::hash(&crate::protocols::native_ctx(), value) {
        return result;
    }
    if let Value::Shared(object) = value {
        let kind = object.kind();
        if let Some(s) = super::set::of(value) {
            return super::set::frozen_hash(&s);
        }
        if super::dict::of(value).is_some() || super::list::of(value).is_some() {
            return Err(Error::Type(format!("unhashable type: '{kind}'")).into());
        }
        // A `tuple` subclass hashes as its items (`tuple.__hash__`).
        if let Some(items) = super::tuple::key_items(value) {
            return hash(&Value::Tuple(items.to_vec()));
        }
        // A `dict`/`list` subclass is unhashable, as its builtin base.
        if super::instance::base(value)?.is_some() {
            return Err(Error::Type(format!("unhashable type: '{kind}'")).into());
        }
        // A Basic-backed instance hashes as its node (`Basic.__hash__`), or,
        // with non-Basic arguments, as its argument tuple (A7.3b).
        if let Some(raw) = super::instance::basic_raw_args(value) {
            return hash(&Value::Tuple(raw.to_vec()));
        }
        if let Some((_, node)) = super::instance::basic(value) {
            return crate::value_hash::hash_value(&Value::Expr(node));
        }
        if let Some(state) = super::instance::of(value) {
            let spec = super::instance::spec(&state)?;
            // Python suppresses inherited identity hashing when a class
            // defines equality without explicitly defining a hash.
            if super::class::find_method(spec, "__eq__").is_some()
                && super::class::find_method(spec, "__hash__").is_none()
            {
                return Err(Error::Type(format!("unhashable type: '{}'", spec.name)).into());
            }
        }
        // Instances otherwise inherit `object.__hash__`.
        return Ok((object.identity() >> 4) as i64);
    }
    match value {
        // CPython's own hashes (`None` is a constant since 3.12; `bytes`
        // under `PYTHONHASHSEED=0`), so a native set iterates as CPython's.
        Value::None => return Ok(0xFCA8_6420),
        // Seed zero always (hash policy, object-E review §9): a native table
        // never changes its string hashes when a runtime installs its own
        // seeded hash, and never attaches to a runtime to hash.
        Value::Str(text) => {
            return Ok(bela_core::python_hash::fixed_seed_str_hash(text) as i64);
        }
        Value::Bytes(bytes) => {
            return Ok(bela_core::python_hash::fixed_seed_bytes_hash(bytes) as i64);
        }
        _ => {}
    }
    if let Value::Tuple(items) = value {
        let hashes = items.iter().map(hash).collect::<Result<Vec<_>>>()?;
        return Ok(bela_core::python_hash::tuple_hash_values(hashes));
    }
    // Classes hash by identity (`type.__hash__`): a function class by what
    // it makes, a class identity by its name.
    match value {
        Value::Function(f) => return Ok(fixed_hash(f)),
        Value::Class(name) => return Ok(fixed_hash(name)),
        // A published native class and its runtime view share the identity
        // hash bound when that canonical class was installed.
        Value::ClassIdentity(class) => return Ok(class.native_hash()),
        _ => {}
    }
    crate::value_hash::hash_value(value)
}

/// A deterministic hash (fixed SipHash keys) of a native class value.
fn fixed_hash(value: &impl std::hash::Hash) -> i64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    let v = (h.finish() >> 2) as i64;
    if v == -1 { -2 } else { v }
}

/// `hash(obj)` of what a `__hash__` returned: an int, reduced as CPython
/// reduces it.
fn hash_result(v: &Value) -> Result<i64> {
    use num_traits::ToPrimitive;
    match v {
        Value::Int(integer) => {
            // slot_tp_hash passes a fitting Py_hash_t through unchanged;
            // only an oversized __hash__ result uses the integer hash.
            if let Some(hash) = integer.to_big().to_isize() {
                return Ok(if hash == -1 { -2 } else { hash as i64 });
            }
            crate::value_hash::hash_value(v)
        }
        Value::Bool(value) => Ok(i64::from(*value)),
        _ => Err(Error::Type("__hash__ method should return an integer".into()).into()),
    }
}

/// The class of a Native engine instance (a Hosted view hashes and
/// compares on its runtime).
fn native_spec(v: &Value) -> Option<&'static super::class::ClassSpec> {
    let state = super::instance::of(v)?;
    match super::instance::split(&state).ok()? {
        super::instance::Split::Native(_, spec, _) => Some(spec),
        super::instance::Split::Hosted(_) => None,
    }
}

/// Whether a native class defines its own equality (a registered `__eq__`
/// along its native MRO): its instances are *content keys* (A2.4).
pub fn content_class(spec: &'static super::class::ClassSpec) -> bool {
    super::class::find_method(spec, "__eq__").is_some()
}

/// Whether `v` is an engine instance (Native or Hosted) whose native class
/// defines `__eq__`.
pub fn defines_eq(v: &Value) -> bool {
    super::instance::of(v)
        .and_then(|s| super::instance::spec(&s).ok())
        .is_some_and(content_class)
}

/// Whether `v` is a Native instance whose class defines `__eq__`.
fn content_instance(v: &Value) -> bool {
    native_spec(v).is_some_and(content_class)
}

/// Whether `v` is a content key: a Native instance whose class defines
/// `__eq__`, or a tuple or frozenset holding one (`(a, b)` rule keys, CNF
/// clauses). Tables compare content keys only by identity under their
/// lock; [`resolve`] finds the equal stored key first, with no lock held.
pub fn is_content_key(v: &Value) -> bool {
    if content_instance(v) {
        return true;
    }
    if let Value::Tuple(items) = v {
        return items.iter().any(is_content_key);
    }
    super::set::frozen(v).is_some_and(|t| t.iter().any(|super::set::Key(x)| is_content_key(x)))
}

thread_local! {
    /// Inside [`content_scope`]: the first error a content comparison raised.
    static SCOPE: std::cell::RefCell<Option<Option<crate::NativeError>>> =
        const { std::cell::RefCell::new(None) };
}

/// Runs `f` with content equality on (contract A2.4): [`equal`] compares
/// content keys by their classes' `__eq__`. Only for work on tables no lock
/// guards (snapshots, tables being built); the first error an `__eq__`
/// raised is returned after `f`.
pub fn content_scope<R>(f: impl FnOnce() -> Result<R>) -> Result<R> {
    let nested = SCOPE.with(|s| {
        let mut s = s.borrow_mut();
        if s.is_some() {
            return true;
        }
        *s = Some(None);
        false
    });
    if nested {
        return f();
    }
    // Closed while a panic unwinds too; normally the take below has done it.
    let _scope = bela_core::unwind::OnDrop(|| drop(SCOPE.with(|s| s.borrow_mut().take())));
    let r = f();
    let failed = SCOPE.with(|s| s.borrow_mut().take().flatten());
    match (r, failed) {
        (Err(e), _) | (Ok(_), Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
    }
}

fn in_scope() -> bool {
    SCOPE.with(|s| s.borrow().is_some())
}

/// `a == b` by the classes' `__eq__` (inside [`content_scope`]).
fn content_equal(a: &Value, b: &Value) -> bool {
    let c = crate::protocols::native_ctx();
    match super::compare::rich_equal(&c, a, b).and_then(|v| c.truthy(&v)) {
        Ok(equal) => equal,
        Err(e) => {
            SCOPE.with(|s| {
                if let Some(slot @ None) = s.borrow_mut().as_mut() {
                    *slot = Some(e);
                }
            });
            false
        }
    }
}

/// The stored key among `candidates` (the stored keys with `k`'s hash, in
/// table order) that the content key `k` equals: `stored == k` by the
/// classes' own `__eq__` (reflected first for a subclass operand; item by
/// item for tuples and frozensets), run with no table lock held. None when
/// no candidate is equal.
pub fn resolve(c: &crate::Ctx<'_>, k: &Value, candidates: Vec<Value>) -> Result<Option<Value>> {
    content_scope(|| {
        Ok(candidates
            .into_iter()
            .find(|stored| c.host.same_object(stored, k) || equal(stored, k)))
    })
}

/// Native key equality (only ever called on equal hashes).
pub fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        // A `tuple` subclass equals its items, as a tuple (A7.3c).
        (Value::Shared(_), _) | (_, Value::Shared(_))
            if super::tuple::key_items(a).is_some() || super::tuple::key_items(b).is_some() =>
        {
            let items = |v: &Value| match super::tuple::key_items(v) {
                Some(items) => Value::Tuple(items.to_vec()),
                None => v.clone(),
            };
            match (a, b) {
                (Value::Shared(x), Value::Shared(y)) if x.is(y) => true,
                _ => equal(&items(a), &items(b)),
            }
        }
        (Value::Shared(x), Value::Shared(y)) => {
            x.is(y)
                || basic_equal(a, b)
                || match (super::set::frozen(a), super::set::frozen(b)) {
                    // Frozensets are keys by contents, read without locking
                    // either (their contents are immutable).
                    (Some(p), Some(q)) => p.set_eq(&q),
                    _ => {
                        in_scope()
                            && (content_instance(a) || content_instance(b))
                            && content_equal(a, b)
                    }
                }
        }
        (Value::Tuple(xs), Value::Tuple(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| equal(x, y))
        }
        (Value::Float(x), Value::Float(y)) if x.is_nan() && y.is_nan() => false,
        (Value::Function(x), Value::Function(y)) => x == y,
        (Value::Function(_), _) | (_, Value::Function(_)) => false,
        // Expr's fast equality is context-local. A retained dictionary can
        // outlive its caller context and receive an equivalent key from a
        // different context; compare the full immutable storage, not pointers.
        (Value::Expr(x), Value::Expr(y)) => crate::native_eq(a, b) || x.cmp(y).is_eq(),
        _ => crate::native_eq(a, b),
    }
}

/// `Basic.__eq__` of two Basic-backed instances: same class, same node.
pub fn basic_equal(a: &Value, b: &Value) -> bool {
    // Immutable facts read without locking either instance.
    // A class with its own `__eq__` (codegen's `Token` comparing fields that
    // are not arguments) is a content key, never equal by node alone.
    match (super::instance::basic(a), super::instance::basic(b)) {
        (Some((s, p)), Some((t, q))) if std::ptr::eq(s, t) && !content_class(s) => {
            match (
                super::instance::basic_raw_args(a),
                super::instance::basic_raw_args(b),
            ) {
                (None, None) => p == q,
                // Non-Basic arguments compare as `_hashable_content` does:
                // the argument tuples, element by element (A7.3b).
                (x, y) => {
                    let args = |raw: Option<std::sync::Arc<[Value]>>, node: &bela_core::Expr| {
                        raw.map(|r| r.to_vec()).unwrap_or_else(|| {
                            node.args().iter().cloned().map(Value::Expr).collect()
                        })
                    };
                    let (l, r) = (args(x, &p), args(y, &q));
                    l.len() == r.len() && l.iter().zip(&r).all(|(u, v)| crate::native_eq(u, v))
                }
            }
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "key/tests.rs"]
mod tests;
