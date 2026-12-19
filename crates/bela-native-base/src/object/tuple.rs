//! `tuple` subclasses and `namedtuple`-backed classes (contract A7.3c,
//! object-L, G17): `class LoadBase(ABC, namedtuple('LoadBase', ['location',
//! 'vector']))`, `Inertia(namedtuple(...))`.
//!
//! An instance's builtin part is an immutable `Value::Tuple` (its items,
//! given once by `tuple.__new__`), next to its own `__dict__`. Natively:
//!
//! - construction without a registered `__new__` is the namedtuple's
//!   generated `__new__(_cls, *fields)` (CPython's binding messages, named
//!   `{typename}.__new__()`), or `tuple.__new__(cls, iterable=())`;
//!   `super().__new__(cls, ...)` and `Base.__new__(cls, ...)` reach it;
//! - field names are read-only data descriptors (`can't set attribute`);
//!   `_fields`, `_asdict()`, `_replace(**kw)` (`tuple.__new__` on
//!   `type(self)`, never its `__new__`), `count`, `index`,
//!   `__getnewargs__`; the namedtuple `repr` (`Name(f=v, ...)`, by the
//!   instance's current class name);
//! - indexing, `len`, `in`, iteration, equality and hashing are the
//!   tuple's; item assignment names the class.
use std::sync::{Arc, Mutex, OnceLock};

use crate::class_identity::Class;
use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::class::{self, ClassSpec, Layout};
use super::instance;

/// The namedtuple typename and fields of `spec`'s layout (None: not a tuple
/// subclass; an empty typename: a plain `tuple` subclass).
pub fn layout(spec: &'static ClassSpec) -> Option<(&'static str, &'static [&'static str])> {
    match class::layout(spec) {
        Layout::TupleSubclass {
            typename, fields, ..
        } => Some((typename, fields)),
        _ => None,
    }
}

/// The items of a Native tuple-subclass instance (None for any other value).
pub fn items(value: &Value) -> Result<Option<Vec<Value>>> {
    Ok(match instance::base(value)? {
        Some(Value::Tuple(items)) => Some(items),
        _ => None,
    })
}

/// A Native instance of the tuple subclass `spec` (current class `class`)
/// holding `items`: `tuple.__new__(cls, items)`, nothing else run.
pub fn instance(spec: &'static ClassSpec, class: &Class, items: Vec<Value>) -> Result<Value> {
    let state = instance::new(spec, class.clone());
    instance::set_base(&state, Value::Tuple(items))?;
    Ok(Value::Shared(state.object()))
}

type Registry = std::collections::HashMap<usize, (crate::shared::WeakObject, Arc<[Value]>)>;

/// The immutable items of every Native-born tuple-subclass instance, by
/// identity (a leaf lock): key hashing and equality read them without
/// locking the instance, inside a container's lock.
fn registry() -> &'static Mutex<Registry> {
    static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
    REGISTRY.get_or_init(Default::default)
}

/// Record `state`'s items (once, when they are given).
pub fn register(state: &instance::State, items: Vec<Value>) {
    let object = state.object();
    let mut displaced = Vec::new();
    {
        let mut registry = registry().lock().unwrap_or_else(|e| e.into_inner());
        if registry.len() % 256 == 255 {
            let dead: Vec<usize> = registry
                .iter()
                .filter(|(_, (w, _))| !w.is_alive())
                .map(|(k, _)| *k)
                .collect();
            displaced.extend(dead.into_iter().filter_map(|k| registry.remove(&k)));
        }
        displaced.extend(registry.insert(object.identity(), (object.downgrade(), items.into())));
    }
    drop(displaced);
}

/// The items of a Native-born tuple-subclass instance, unlocked.
pub fn key_items(value: &Value) -> Option<Arc<[Value]>> {
    let Value::Shared(object) = value else {
        return None;
    };
    let registry = registry().lock().unwrap_or_else(|e| e.into_inner());
    let (weak, items) = registry.get(&object.identity())?;
    weak.upgrade().filter(|live| live.is(object))?;
    Some(items.clone())
}

/// The class receiving `__new__`: a registered tuple subclass.
fn receiving(cls: &Value, owner: &str) -> Result<(Class, &'static ClassSpec)> {
    let Value::ClassIdentity(class) = cls else {
        return Err(Error::Type(format!(
            "{owner}(X): X is not a type object ({})",
            cls.builtin_type_name().unwrap_or("object")
        ))
        .into());
    };
    let info = class.info()?;
    let key = format!("{}.{}", info.module, info.name);
    let spec = class::spec(&key)
        .filter(|s| layout(s).is_some())
        .ok_or_else(|| {
            Error::Type(format!(
                "{owner}({}): {} is not a subtype of tuple",
                info.name, info.name
            ))
        })?;
    Ok((class.clone(), spec))
}

/// `tuple.__new__(cls, iterable=())` natively.
pub fn tuple_new(c: &Ctx<'_>, args: &[Value], kwargs: &[(String, Value)]) -> Result<Value> {
    let Some(cls) = args.first() else {
        return Err(Error::Type("tuple.__new__(): not enough arguments".into()).into());
    };
    let (class, spec) = receiving(cls, "tuple.__new__")?;
    if !kwargs.is_empty() {
        return Err(Error::Type("tuple() takes no keyword arguments".into()).into());
    }
    if args.len() > 2 {
        return Err(Error::Type(format!(
            "tuple expected at most 1 argument, got {}",
            args.len() - 1
        ))
        .into());
    }
    let items = match args.get(1) {
        None => Vec::new(),
        Some(iterable) => collect(c, iterable)?,
    };
    instance(spec, &class, items)
}

fn collect(c: &Ctx<'_>, iterable: &Value) -> Result<Vec<Value>> {
    if let Some(items) = items(iterable)? {
        return Ok(items);
    }
    if let Value::Tuple(items) | Value::List(items) = iterable {
        return Ok(items.clone());
    }
    if let Some(l) = super::list::of(iterable)
        && super::list::host(&l)?.is_none()
    {
        return super::list::items(&l);
    }
    let it = super::iter::of(c, iterable)?;
    let mut out = Vec::new();
    while let Some(v) = c.host.next_object(&it)? {
        out.push(v);
    }
    Ok(out)
}

/// The namedtuple's generated `__new__(_cls, f1, f2, ...)` for the class
/// `args[0]`, or `tuple.__new__` for a plain tuple subclass.
pub fn new(c: &Ctx<'_>, args: &[Value], kwargs: &[(String, Value)]) -> Result<Value> {
    let Some(cls) = args.first() else {
        return Err(Error::Type("__new__(): not enough arguments".into()).into());
    };
    let (class, spec) = receiving(cls, "tuple.__new__")?;
    let (typename, fields) = layout(spec).expect("a tuple subclass");
    if typename.is_empty() {
        return tuple_new(c, args, kwargs);
    }
    let name = format!("{typename}.__new__()");
    let positional = &args[1..];
    if positional.len() > fields.len() {
        return Err(Error::Type(format!(
            "{name} takes {} positional arguments but {} were given",
            fields.len() + 1,
            positional.len() + 1
        ))
        .into());
    }
    let mut slots: Vec<Option<Value>> = positional.iter().cloned().map(Some).collect();
    slots.resize(fields.len(), None);
    for (k, v) in kwargs {
        let Some(i) = fields.iter().position(|f| f == k) else {
            return Err(
                Error::Type(format!("{name} got an unexpected keyword argument '{k}'")).into(),
            );
        };
        if slots[i].is_some() {
            return Err(
                Error::Type(format!("{name} got multiple values for argument '{k}'")).into(),
            );
        }
        slots[i] = Some(v.clone());
    }
    let missing: Vec<&str> = fields
        .iter()
        .zip(&slots)
        .filter(|(_, v)| v.is_none())
        .map(|(f, _)| *f)
        .collect();
    if !missing.is_empty() {
        let quoted: Vec<String> = missing.iter().map(|m| format!("'{m}'")).collect();
        let list = match quoted.len() {
            1 => quoted[0].clone(),
            2 => format!("{} and {}", quoted[0], quoted[1]),
            n => format!("{}, and {}", quoted[..n - 1].join(", "), quoted[n - 1]),
        };
        let plural = if missing.len() == 1 { "" } else { "s" };
        return Err(Error::Type(format!(
            "{name} missing {} required positional argument{plural}: {list}",
            missing.len()
        ))
        .into());
    }
    instance(
        spec,
        &class,
        slots.into_iter().map(|v| v.expect("bound")).collect(),
    )
}

/// A field (read-only data descriptor) of a Native namedtuple instance.
pub fn field(spec: &'static ClassSpec, obj: &Value, name: &str) -> Result<Option<Value>> {
    let Some((_, fields)) = layout(spec) else {
        return Ok(None);
    };
    let Some(i) = fields.iter().position(|f| *f == name) else {
        return Ok(None);
    };
    Ok(items(obj)?.and_then(|items| items.get(i).cloned()))
}

/// Whether `name` is a field descriptor of `spec` (assignment refused).
pub fn is_field(spec: &'static ClassSpec, name: &str) -> bool {
    layout(spec).is_some_and(|(_, fields)| fields.contains(&name))
}

/// `_fields`, a namedtuple class attribute.
pub fn class_field_names(spec: &'static ClassSpec) -> Option<Value> {
    let (typename, fields) = layout(spec)?;
    (!typename.is_empty()).then(|| Value::Tuple(fields.iter().map(|f| Value::str(f)).collect()))
}

/// The namedtuple `__repr__`: `Name(f1=v1, f2=v2)` by the current class
/// name; a plain tuple subclass shows as its tuple.
pub fn repr(c: &Ctx<'_>, obj: &Value, spec: &'static ClassSpec) -> Result<Option<String>> {
    let Some((typename, fields)) = layout(spec) else {
        return Ok(None);
    };
    let Some(items) = items(obj)? else {
        return Ok(None);
    };
    if typename.is_empty() {
        return super::repr::of(c, &Value::Tuple(items)).map(Some);
    }
    let state = instance::of(obj).expect("an instance");
    let name = instance::class(&state)?.info()?.name.to_string();
    let mut parts = Vec::with_capacity(items.len());
    for (f, v) in fields.iter().zip(&items) {
        parts.push(format!("{f}={}", super::repr::of(c, v)?));
    }
    Ok(Some(format!("{name}({})", parts.join(", "))))
}

/// The tuple and namedtuple methods of a Native tuple-subclass instance:
/// None when `name` is not one of them.
pub fn call(
    c: &Ctx<'_>,
    obj: &Value,
    spec: &'static ClassSpec,
    name: &str,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Option<Value>> {
    let Some((typename, fields)) = layout(spec) else {
        return Ok(None);
    };
    let Some(items) = items(obj)? else {
        return Ok(None);
    };
    let named = !typename.is_empty();
    let no_kwargs = |method: &str| -> Result<()> {
        if kwargs.is_empty() {
            Ok(())
        } else {
            Err(Error::Type(format!("{method}() takes no keyword arguments")).into())
        }
    };
    Ok(Some(match name {
        "count" => {
            no_kwargs("tuple.count")?;
            arity("tuple.count", args, 1)?;
            let mut n = 0;
            for v in &items {
                if super::compare::equal(c, v, &args[0])? {
                    n += 1;
                }
            }
            Value::int(n)
        }
        "index" => {
            no_kwargs("tuple.index")?;
            index(c, &items, args)?
        }
        "__getnewargs__" => {
            no_kwargs("__getnewargs__")?;
            arity("__getnewargs__", args, 0)?;
            Value::Tuple(items)
        }
        "_asdict" if named => {
            no_kwargs("_asdict")?;
            arity("_asdict", args, 0)?;
            let d = super::dict::new(super::dict::Flavor::Dict);
            for (f, v) in fields.iter().zip(items) {
                super::dict::set_item(c, &d, Value::str(f), v)?;
            }
            Value::Shared(d.object())
        }
        "_replace" if named => {
            if !args.is_empty() {
                return Err(Error::Type(format!(
                    "{typename}._replace() takes 1 positional argument but {} were given",
                    args.len() + 1
                ))
                .into());
            }
            let mut items = items;
            let mut pending: Vec<&(String, Value)> = kwargs.iter().collect();
            for (i, f) in fields.iter().enumerate() {
                if let Some(at) = pending.iter().position(|(k, _)| k == f) {
                    items[i] = pending.remove(at).1.clone();
                }
            }
            if !pending.is_empty() {
                let names: Vec<String> = pending.iter().map(|(k, _)| format!("'{k}'")).collect();
                return Err(Error::InvalidArgument(format!(
                    "Got unexpected field names: [{}]",
                    names.join(", ")
                ))
                .into());
            }
            let state = instance::of(obj).expect("an instance");
            let class = instance::class(&state)?;
            instance(spec, &class, items)?
        }
        _ => return Ok(None),
    }))
}

/// The same primitive for a tuple value and a tuple-subclass builtin part.
pub fn index(c: &Ctx<'_>, items: &[Value], args: &[Value]) -> Result<Value> {
    if args.is_empty() || args.len() > 3 {
        return Err(Error::Type(format!(
            "index expected at least 1 argument, got {}",
            args.len(),
        ))
        .into());
    }
    let len = items.len() as i64;
    let bound = |i: usize, default: i64| -> Result<i64> {
        let Some(v) = args.get(i) else {
            return Ok(default);
        };
        let v = c.index(v, "index")?;
        Ok(if v < 0 { (v + len).max(0) } else { v.min(len) })
    };
    let (start, stop) = (bound(1, 0)?, bound(2, len)?);
    for i in start..stop.max(start) {
        if super::compare::equal(c, &items[i as usize], &args[0])? {
            return Ok(Value::int(i));
        }
    }
    Err(Error::InvalidArgument("tuple.index(x): x not in tuple".into()).into())
}

fn arity(name: &str, args: &[Value], n: usize) -> Result<()> {
    if args.len() == n {
        return Ok(());
    }
    Err(match n {
        0 => Error::Type(format!(
            "{name}() takes no arguments ({} given)",
            args.len()
        )),
        _ => Error::Type(format!(
            "{name}() takes exactly one argument ({} given)",
            args.len()
        )),
    }
    .into())
}

/// `obj[k]` of a tuple-subclass instance's items (indices and slices).
pub fn get_item(c: &Ctx<'_>, items: Vec<Value>, k: &Value) -> Result<Value> {
    if let Ok(i) = c.index(k, "index") {
        let len = items.len();
        return super::normalize(i, len)
            .map(|i| items[i].clone())
            .ok_or_else(|| super::index_error("tuple index out of range"));
    }
    c.host.item_object(c, &Value::Tuple(items), k)
}
