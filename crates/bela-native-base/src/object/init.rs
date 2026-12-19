//! The constructor protocol (contract A7.6): what `type.__call__` does
//! natively for a registered class, and the builtin initializers a
//! `dict`/`list` subclass inherits.
//!
//! - `object.__new__` rejects arguments unless the class defines `__init__`
//!   (CPython's `excess_args` rule), with the class's own name.
//! - A class whose `__new__` is inherited from `dict`/`list` and with no
//!   `__init__` of its own runs `dict.__init__`/`list.__init__` on its
//!   builtin part, with CPython's argument rules and messages.
//! - `dict.update`/`dict.__init__` share CPython's `dict_merge` (a mapping
//!   by `keys()` then `[]`, else a sequence of pairs), and
//!   `list.extend`/`list.__init__` its iteration.
use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::{dict, instance, iter, list, poisoned, slot};

fn type_error(message: String) -> crate::NativeError {
    Error::Type(message).into()
}

fn is_type_error(e: &crate::NativeError) -> bool {
    matches!(e, crate::NativeError::Core(Error::Type(_)))
}

/// `object.__new__(cls, *args)` with no `__init__` defined: CPython's
/// `"{name}() takes no arguments"`.
pub fn reject_arguments(name: &str, args: usize, kwargs: usize) -> Result<()> {
    if args + kwargs > 0 {
        return Err(type_error(format!("{name}() takes no arguments")));
    }
    Ok(())
}

/// The next item of an iterator `iter::of` returned.
fn next(c: &Ctx<'_>, it: &Value) -> Result<Option<Value>> {
    match it {
        Value::Iter(f) => (f.lock().map_err(poisoned)?)(),
        _ => c.host.next_object(it),
    }
}

/// `getattr(arg, 'keys', None)` as `dict_merge` probes it.
fn keys_attribute(c: &Ctx<'_>, arg: &Value) -> Result<Option<Value>> {
    let found = if instance::of(arg).is_some() {
        super::attr::get(c, arg, "keys")
    } else {
        c.host.borrow_attr(arg, "keys")
    };
    match found {
        Ok(v) => Ok(Some(v)),
        Err(crate::NativeError::Core(Error::Attribute(_) | Error::Unsupported(_))) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The items of a dict whose own iteration CPython copies directly: an
/// engine dict, or a `dict` subclass that overrides neither `keys` nor
/// `__iter__` (`PyDict_Check(b) && tp_iter == dict_iter`).
fn direct_items(c: &Ctx<'_>, arg: &Value) -> Result<Option<Vec<(Value, Value)>>> {
    if let Value::Dict(pairs) = arg {
        return Ok(Some(pairs.clone()));
    }
    if let Some(d) = dict::of(arg) {
        return dict::items(c, &d).map(Some);
    }
    if let Some(state) = instance::of(arg)
        && let instance::Split::Native(_, spec, _) = instance::split(&state)?
        && super::class::find_method(spec, "keys").is_none()
        && super::class::find_method(spec, "__iter__").is_none()
        && let Some(part) = instance::base(arg)?
        && let Some(d) = dict::of(&part)
    {
        return dict::items(c, &d).map(Some);
    }
    Ok(None)
}

/// CPython's `dict_merge(d, arg)` / `dict_merge_from_seq2`: what
/// `d.update(arg)`, `dict.__init__(d, arg)` and `dict(arg)` do with `arg`.
pub fn dict_merge(c: &Ctx<'_>, d: &dict::State, arg: &Value) -> Result<()> {
    if let Some(items) = direct_items(c, arg)? {
        for (k, v) in items {
            dict::set_item(c, d, k, v)?;
        }
        return Ok(());
    }
    if let Some(keys) = keys_attribute(c, arg)? {
        let keys = c.host.call_object(&keys, vec![])?;
        let it = iter::of(c, &keys)?;
        while let Some(k) = next(c, &it)? {
            let v = slot::get_item(c, arg, &k)?;
            dict::set_item(c, d, k, v)?;
        }
        return Ok(());
    }
    let it = iter::of(c, arg)?;
    let mut i = 0usize;
    let modern = c.host.cpython_minor() >= 14;
    while let Some(item) = next(c, &it)? {
        let not_sequence = || {
            type_error(if modern {
                "object is not iterable".into()
            } else {
                format!("cannot convert dictionary update sequence element #{i} to a sequence")
            })
        };
        let inner = match iter::of(c, &item) {
            Ok(inner) => inner,
            Err(e) if is_type_error(&e) => return Err(not_sequence()),
            Err(e) => return Err(e),
        };
        let mut pair = Vec::new();
        loop {
            match next(c, &inner) {
                Ok(Some(v)) => pair.push(v),
                Ok(None) => break,
                Err(e) if is_type_error(&e) && !modern => return Err(not_sequence()),
                Err(e) => return Err(e),
            }
        }
        let n = pair.len();
        let Ok([k, v]) = <[Value; 2]>::try_from(pair) else {
            return Err(Error::InvalidArgument(format!(
                "dictionary update sequence element #{i} has length {n}; 2 is required"
            ))
            .into());
        };
        dict::set_item(c, d, k, v)?;
        i += 1;
    }
    Ok(())
}

/// `d.update(*args, **kwargs)` (`name` is `update` or `dict` for the
/// initializer, as CPython's argument messages say).
pub fn dict_update(
    c: &Ctx<'_>,
    d: &dict::State,
    name: &str,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<()> {
    if args.len() > 1 {
        return Err(type_error(format!(
            "{name} expected at most 1 argument, got {}",
            args.len()
        )));
    }
    if let Some(arg) = args.first() {
        dict_merge(c, d, arg)?;
    }
    for (k, v) in kwargs {
        dict::set_item(c, d, Value::str(k), v.clone())?;
    }
    Ok(())
}

/// `l.extend(iterable)`: the items `iter(iterable)` yields, appended as
/// they come (a list or tuple operand is copied first, as CPython's fast
/// path does, so `l.extend(l)` doubles `l`).
pub fn list_extend(c: &Ctx<'_>, l: &list::State, iterable: &Value) -> Result<()> {
    let snapshot = match iterable {
        Value::List(items) | Value::Tuple(items) => Some(items.clone()),
        v => match list::of(v) {
            Some(other) if list::host(&other)?.is_none() => Some(list::items(&other)?),
            _ => None,
        },
    };
    if let Some(items) = snapshot {
        for item in items {
            list::append(l, item)?;
        }
        return Ok(());
    }
    let it = iter::of(c, iterable)?;
    while let Some(item) = next(c, &it)? {
        list::append(l, item)?;
    }
    Ok(())
}

/// `list.__init__(l, *args, **kwargs)`: clears `l`, then extends it.
pub fn list_init(
    c: &Ctx<'_>,
    l: &list::State,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<()> {
    if !kwargs.is_empty() {
        return Err(type_error("list() takes no keyword arguments".into()));
    }
    if args.len() > 1 {
        return Err(type_error(format!(
            "list expected at most 1 argument, got {}",
            args.len()
        )));
    }
    if list::len(l)? > 0 {
        list::clear(l)?;
    }
    if let Some(arg) = args.first() {
        list_extend(c, l, arg)?;
    }
    Ok(())
}

/// The inherited builtin `__init__` of a `dict`/`list` subclass instance
/// (or of an engine dict/list itself): `dict.__init__`/`list.__init__` on
/// its builtin part. None when `this` has no builtin part.
pub fn builtin_init(
    c: &Ctx<'_>,
    this: &Value,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Option<()>> {
    let part = instance::base(this)?.unwrap_or_else(|| this.clone());
    if let Some(d) = dict::of(&part) {
        return dict_update(c, &d, "dict", args, kwargs).map(Some);
    }
    if let Some(l) = list::of(&part) {
        return list_init(c, &l, args, kwargs).map(Some);
    }
    Ok(None)
}

/// `collections.defaultdict(default_factory=None, /, *args, **kwargs)`
/// natively (contract A7.8): the factory must be callable or `None`; the
/// rest initialize the dict as `dict.__init__` does.
pub fn default_dict(c: &Ctx<'_>, args: &[Value], kwargs: &[(String, Value)]) -> Result<Value> {
    let (factory, rest) = match args.split_first() {
        Some((factory, rest)) => (factory.clone(), rest),
        None => (Value::None, args),
    };
    let not_callable = matches!(
        factory,
        Value::Int(_)
            | Value::Bool(_)
            | Value::Float(_)
            | Value::Str(_)
            | Value::Tuple(_)
            | Value::List(_)
            | Value::Dict(_)
            | Value::Set(_)
            | Value::FrozenSet(_)
    ) || dict::of(&factory).is_some()
        || list::of(&factory).is_some()
        || super::set::of(&factory).is_some();
    if not_callable {
        return Err(type_error("first argument must be callable or None".into()));
    }
    let d = dict::new_default(factory);
    if !rest.is_empty() || !kwargs.is_empty() {
        dict_update(c, &d, "dict", rest, kwargs)?;
    }
    Ok(Value::Shared(d.object()))
}

/// `object.__new__`'s abstract-class check (contract A7.6): a class whose
/// `__abstractmethods__` (a class attribute, as ABCMeta or a direct
/// assignment sets it) is non-empty cannot be instantiated.
pub fn check_abstract(
    c: &Ctx<'_>,
    spec: &'static super::class::ClassSpec,
    name: &str,
) -> Result<()> {
    let Some(methods) = super::class::class_attr(c, spec, "__abstractmethods__")? else {
        return Ok(());
    };
    let mut names = iter::items(c, &methods)?
        .iter()
        .map(|m| match m {
            Value::Str(s) => Ok(s.to_string()),
            m => c.host.to_str(m),
        })
        .collect::<Result<Vec<_>>>()?;
    if names.is_empty() {
        return Ok(());
    }
    names.sort();
    let plural = if names.len() == 1 { "" } else { "s" };
    let list = names
        .iter()
        .map(|n| format!("'{n}'"))
        .collect::<Vec<_>>()
        .join(", ");
    Err(type_error(format!(
        "Can't instantiate abstract class {name} without an implementation for abstract method{plural} {list}"
    )))
}
