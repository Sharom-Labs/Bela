//! The builtin methods of engine containers, with CPython's arity rules and
//! messages (what a native caller gets from `d.get(k)`, `l.append(x)`, ...).
//! Hosted containers never come here: their runtime runs its own methods.
use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::{dict, list, set};

/// CPython's argument-count errors for a builtin method `name`
/// (`"dict.clear"`): `METH_NOARGS`/`METH_O` name the qualified method,
/// slot wrappers (`__len__`) say "expected", and ranged methods use the
/// bare name.
fn arity(name: &str, args: &[Value], min: usize, max: usize) -> Result<()> {
    let n = args.len();
    if n < min || n > max {
        let bare = name.rsplit('.').next().unwrap_or(name);
        let message = match (min, max) {
            _ if min == max
                && matches!(
                    bare,
                    "__len__" | "__iter__" | "__repr__" | "__eq__" | "__ne__" | "__int__"
                ) =>
            {
                let plural = if min == 1 { "" } else { "s" };
                format!("expected {min} argument{plural}, got {n}")
            }
            (0, 0) => format!("{name}() takes no arguments ({n} given)"),
            (a, b) if a == b => format!("{name}() takes exactly one argument ({n} given)"),
            (a, _) if n < a => format!("{bare} expected at least {a} argument, got {n}"),
            (_, b) => format!("{bare} expected at most {b} arguments, got {n}"),
        };
        return Err(Error::Type(message).into());
    }
    Ok(())
}

fn hosted_call(
    c: &Ctx<'_>,
    object: Value,
    name: &str,
    args: &[Value],
    own: impl FnOnce(&str, Vec<Value>) -> Result<Value>,
) -> Result<Value> {
    if c.host.exports_containers() {
        c.host
            .call_method_preserving(&object, name, args.to_vec(), vec![])
    } else {
        own(name, args.to_vec())
    }
}

/// `obj.name(*args)` for an engine list, dict or set, or None for anything else.
pub fn call(c: &Ctx<'_>, obj: &Value, name: &str, args: &[Value]) -> Result<Option<Value>> {
    if let Value::Tuple(items) = obj
        && name == "index"
    {
        return super::tuple::index(c, items, args).map(Some);
    }
    if name == "__int__" && matches!(obj, Value::Int(_) | Value::Bool(_) | Value::Float(_)) {
        arity("int.__int__", args, 0, 0)?;
        return c.host.int(obj).map(|integer| Some(Value::Int(integer)));
    }
    // A wire container is an immutable input snapshot, but its builtin
    // copy() still produces a fresh mutable owner, with shallow item aliases.
    // Do not recursively adopt snapshots here: this is not deepcopy.
    if name == "copy" {
        match obj {
            Value::List(items) => {
                arity("list.copy", args, 0, 0)?;
                return Ok(Some(Value::Shared(list::new(items.clone()).object())));
            }
            Value::Dict(items) => {
                arity("dict.copy", args, 0, 0)?;
                let copied = dict::new(dict::Flavor::Dict);
                for (key, value) in items {
                    dict::set_item(c, &copied, key.clone(), value.clone())?;
                }
                return Ok(Some(Value::Shared(copied.object())));
            }
            _ => {}
        }
    }
    if let Value::Dict(entries) = obj
        && name == "get"
    {
        arity("dict.get", args, 1, 2)?;
        c.host.hash_value(&args[0])?;
        let value = crate::indexed::dictionary_item(c, entries, &args[0])?;
        return Ok(Some(
            value.unwrap_or_else(|| args.get(1).cloned().unwrap_or(Value::None)),
        ));
    }
    // Literal wire dictionaries are immutable value snapshots, not mutable
    // source owners. Give their read-only views the ordinary container path;
    // real source dictionaries retain their authoritative shared/host store.
    if let Value::Dict(items) = obj
        && matches!(name, "items" | "keys" | "values")
    {
        arity(&format!("dict.{name}"), args, 0, 0)?;
        let snapshot = dict::new(dict::Flavor::Dict);
        for (key, value) in items {
            dict::set_item(c, &snapshot, key.clone(), value.clone())?;
        }
        let kind = match name {
            "keys" => super::iter::Kind::Keys,
            "values" => super::iter::Kind::Values,
            _ => super::iter::Kind::Items,
        };
        return Ok(Some(super::iter::view(&snapshot, kind)));
    }
    if let Some(s) = set::of(obj) {
        if let Some(host) = set::host(&s)? {
            return hosted_call(c, host.object()?, name, args, |n, a| host.call(n, a)).map(Some);
        }
        return set_method(c, obj, &s, name, args).map(Some);
    }
    if let Some(d) = dict::of(obj) {
        if let Some(host) = dict::host(&d)? {
            // The runtime's own object runs its own method: through the
            // caller's runtime (results stay the caller's objects), or, for
            // a native caller with no runtime, through the store's own.
            return hosted_call(c, host.object()?, name, args, |n, a| host.call(n, a)).map(Some);
        }
        if c.host.exports_containers() {
            // A newly born engine dict must be published before a runtime
            // builtin method runs. The runtime then owns the one store,
            // including callback order and mutation during dict.update.
            return c
                .host
                .call_method_preserving(obj, name, args.to_vec(), vec![])
                .map(Some);
        }
        let ordered = dict::flavor(&d)? == dict::Flavor::OrderedDict;
        let arg = |i: usize| args[i].clone();
        return Ok(Some(match name {
            "__eq__" | "__ne__" => {
                arity(name, args, 1, 1)?;
                let other = super::instance::base(&args[0])?.unwrap_or_else(|| args[0].clone());
                let other = super::copy::adopt_snapshot(c, other)?;
                match dict::of(&other) {
                    Some(other) => {
                        let equal = dict::equal(c, &d, &other)?;
                        Value::Bool(if name == "__ne__" { !equal } else { equal })
                    }
                    None => Value::NotImplemented,
                }
            }
            "copy" => {
                arity("dict.copy", args, 0, 0)?;
                super::copy::shallow(c, obj)?
            }
            "get" => {
                arity("dict.get", args, 1, 2)?;
                dict::get(c, &d, &arg(0), args.get(1).cloned().unwrap_or(Value::None))?
            }
            "update" => {
                super::init::dict_update(c, &d, "update", args, &[])?;
                Value::None
            }
            "pop" => {
                arity("dict.pop", args, 1, 2)?;
                dict::pop(c, &d, &arg(0), args.get(1).cloned())?
            }
            "popitem" if ordered => {
                arity("dict.popitem", args, 0, 1)?;
                let last = match args.first() {
                    Some(v) => c.truthy(v)?,
                    None => true,
                };
                let (k, v) = dict::popitem(c, &d, last)?;
                Value::Tuple(vec![k, v])
            }
            "popitem" => {
                arity("dict.popitem", args, 0, 0)?;
                let (k, v) = dict::popitem(c, &d, true)?;
                Value::Tuple(vec![k, v])
            }
            "move_to_end" if ordered => {
                arity("dict.move_to_end", args, 1, 2)?;
                let last = match args.get(1) {
                    Some(v) => c.truthy(v)?,
                    None => true,
                };
                dict::move_to_end(c, &d, &arg(0), last)?;
                Value::None
            }
            "clear" => {
                arity("dict.clear", args, 0, 0)?;
                dict::clear(c, &d)?;
                Value::None
            }
            "keys" | "values" | "items" => {
                arity(&format!("dict.{name}"), args, 0, 0)?;
                let kind = match name {
                    "keys" => super::iter::Kind::Keys,
                    "values" => super::iter::Kind::Values,
                    _ => super::iter::Kind::Items,
                };
                super::iter::view(&d, kind)
            }
            "__iter__" => {
                arity("dict.__iter__", args, 0, 0)?;
                super::iter::of(c, obj)?
            }
            "__repr__" => {
                arity("dict.__repr__", args, 0, 0)?;
                Value::str(&dict::repr(c, &d)?)
            }
            "__len__" => {
                arity("dict.__len__", args, 0, 0)?;
                Value::int(dict::len(c, &d)? as i64)
            }
            "__getitem__" => {
                arity("dict.__getitem__", args, 1, 1)?;
                dict::get_item(c, &d, &arg(0))?
            }
            "__setitem__" => {
                if args.len() != 2 {
                    return Err(
                        Error::Type(format!("expected 2 arguments, got {}", args.len())).into(),
                    );
                }
                dict::set_item(c, &d, arg(0), arg(1))?;
                Value::None
            }
            "__contains__" => {
                arity("dict.__contains__", args, 1, 1)?;
                Value::Bool(dict::contains(c, &d, &arg(0))?)
            }
            "__missing__" if dict::flavor(&d)? == dict::Flavor::DefaultDict => {
                arity("defaultdict.__missing__", args, 1, 1)?;
                dict::missing(c, &d, &arg(0))?
            }
            _ => {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute '{name}'",
                    d.object().kind()
                ))
                .into());
            }
        }));
    }
    if let Some(l) = list::of(obj) {
        if let Some(host) = list::host(&l)? {
            return hosted_call(c, host.object()?, name, args, |n, a| host.call(n, a)).map(Some);
        }
        // CPython's three index diagnostics (`l[i]`, `l.pop(i)`,
        // `l.index(x, i)`), whatever the conversion's own wording.
        let convert = |v: &Value, message: &dyn Fn(String) -> String| -> Result<i64> {
            c.index(v, "index").map_err(|e| match e {
                crate::NativeError::Core(Error::Type(_)) => {
                    Error::Type(message(c.host.type_name(v))).into()
                }
                e => e,
            })
        };
        let index = |v: &Value| {
            convert(v, &|t| {
                format!("'{t}' object cannot be interpreted as an integer")
            })
        };
        let subscript = |v: &Value| {
            convert(v, &|t| {
                format!("list indices must be integers or slices, not {t}")
            })
        };
        let slice_index = |v: &Value| {
            convert(v, &|_| {
                "slice indices must be integers or have an __index__ method".into()
            })
        };
        return Ok(Some(match name {
            "copy" => {
                arity("list.copy", args, 0, 0)?;
                super::copy::shallow(c, obj)?
            }
            "index" => {
                arity("list.index", args, 1, 3)?;
                let n = list::len(&l)? as i64;
                let bound = |i: usize, default: i64| -> Result<i64> {
                    let k = match args.get(i) {
                        Some(v) => slice_index(v)?,
                        None => default,
                    };
                    Ok(if k < 0 { (n + k).max(0) } else { k })
                };
                let mut i = bound(1, 0)?;
                let stop = bound(2, i64::MAX)?;
                let mut found = None;
                while i < stop && i < list::len(&l)? as i64 {
                    let item = list::get_item(&l, i)?;
                    if super::compare::equal(c, &item, &args[0])? {
                        found = Some(i);
                        break;
                    }
                    i += 1;
                }
                match found {
                    Some(i) => Value::int(i),
                    None => {
                        // CPython 3.14 no longer formats the item.
                        let message = if c.host.cpython_minor() >= 14 {
                            "list.index(x): x not in list".to_string()
                        } else {
                            format!("{} is not in list", c.host.repr(&args[0])?)
                        };
                        return Err(Error::InvalidArgument(message).into());
                    }
                }
            }
            "append" => {
                arity("list.append", args, 1, 1)?;
                list::append(&l, args[0].clone())?;
                Value::None
            }
            "extend" => {
                arity("list.extend", args, 1, 1)?;
                super::init::list_extend(c, &l, &args[0])?;
                Value::None
            }
            "insert" => {
                if args.len() != 2 {
                    return Err(Error::Type(format!(
                        "insert expected 2 arguments, got {}",
                        args.len()
                    ))
                    .into());
                }
                list::insert(&l, index(&args[0])?, args[1].clone())?;
                Value::None
            }
            "pop" => {
                arity("list.pop", args, 0, 1)?;
                let i = match args.first() {
                    Some(v) => index(v)?,
                    None => -1,
                };
                list::pop(&l, i)?
            }
            "remove" => {
                arity("list.remove", args, 1, 1)?;
                list::remove(c, &l, &args[0])?;
                Value::None
            }
            "clear" => {
                arity("list.clear", args, 0, 0)?;
                list::clear(&l)?;
                Value::None
            }
            "sort" => sort_call(c, &l, args, &[])?,
            "reverse" => {
                arity("list.reverse", args, 0, 0)?;
                list::reverse(&l)?;
                Value::None
            }
            "__iter__" => {
                arity("list.__iter__", args, 0, 0)?;
                super::iter::of(c, obj)?
            }
            "__repr__" => {
                arity("list.__repr__", args, 0, 0)?;
                Value::str(&list::repr(c, &l)?)
            }
            "__len__" => {
                arity("list.__len__", args, 0, 0)?;
                Value::int(list::len(&l)? as i64)
            }
            "__getitem__" => {
                arity("list.__getitem__", args, 1, 1)?;
                list::get_item(&l, subscript(&args[0])?)?
            }
            _ => {
                return Err(
                    Error::Attribute(format!("'list' object has no attribute '{name}'")).into(),
                );
            }
        }));
    }
    Ok(None)
}

/// `l.sort(*args, **kwargs)` on an engine list: keyword-only `key` and
/// `reverse`, CPython's messages (contract A6.8).
pub fn sort_call(
    c: &Ctx<'_>,
    l: &list::State,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Value> {
    if !args.is_empty() {
        return Err(Error::Type("sort() takes no positional arguments".into()).into());
    }
    let (mut key, mut reverse) = (None, None);
    for (name, value) in kwargs {
        match name.as_str() {
            "key" => key = Some(value.clone()),
            "reverse" => reverse = Some(value.clone()),
            other => {
                return Err(Error::Type(format!(
                    "sort() got an unexpected keyword argument '{other}'"
                ))
                .into());
            }
        }
    }
    super::sort::list_sort(c, l, key, reverse)?;
    Ok(Value::None)
}

/// A Native set's methods (`Objects/setobject.c` names and arity rules).
fn set_method(
    c: &Ctx<'_>,
    obj: &Value,
    s: &set::State,
    name: &str,
    args: &[Value],
) -> Result<Value> {
    let kind = set::flavor(s)?.kind();
    let qualified = format!("{kind}.{name}");
    let one = |args: &[Value]| arity(&qualified, args, 1, 1);
    let operand_is_set = |v: &Value| set::of(v).is_some();
    Ok(match name {
        "add" => {
            one(args)?;
            set::add(c, s, args[0].clone())?;
            Value::None
        }
        "discard" => {
            one(args)?;
            set::discard(c, s, &args[0])?;
            Value::None
        }
        "remove" => {
            one(args)?;
            set::remove(c, s, &args[0])?;
            Value::None
        }
        "pop" => {
            arity(&qualified, args, 0, 0)?;
            set::pop(c, s)?
        }
        "clear" => {
            arity(&qualified, args, 0, 0)?;
            set::clear(c, s)?;
            Value::None
        }
        "copy" => {
            arity(&qualified, args, 0, 0)?;
            set::copy(c, s)?
        }
        "union" | "intersection" | "difference" => set::combine(c, s, name, args)?,
        "symmetric_difference" => {
            one(args)?;
            set::combine(c, s, name, args)?
        }
        "update" | "intersection_update" | "difference_update" => {
            set::update(c, s, name, args)?;
            Value::None
        }
        "symmetric_difference_update" => {
            one(args)?;
            set::update(c, s, name, args)?;
            Value::None
        }
        "issubset" | "issuperset" | "isdisjoint" => {
            one(args)?;
            Value::Bool(set::relation(c, s, name, &args[0])?)
        }
        "__or__" | "__and__" | "__sub__" | "__xor__" => {
            one(args)?;
            if !operand_is_set(&args[0]) {
                return Ok(Value::NotImplemented);
            }
            let method = match name {
                "__or__" => "union",
                "__and__" => "intersection",
                "__sub__" => "difference",
                _ => "symmetric_difference",
            };
            set::combine(c, s, method, args)?
        }
        "__ior__" | "__iand__" | "__isub__" | "__ixor__" => {
            one(args)?;
            if !operand_is_set(&args[0]) {
                return Ok(Value::NotImplemented);
            }
            let method = match name {
                "__ior__" => "update",
                "__iand__" => "intersection_update",
                "__isub__" => "difference_update",
                _ => "symmetric_difference_update",
            };
            set::update(c, s, method, args)?;
            obj.clone()
        }
        "__iter__" => {
            arity(&qualified, args, 0, 0)?;
            set::iterator(s)?
        }
        "__len__" => {
            arity(&qualified, args, 0, 0)?;
            Value::int(set::len(c, s)? as i64)
        }
        "__contains__" => {
            one(args)?;
            Value::Bool(set::contains(c, s, &args[0])?)
        }
        _ => {
            return Err(
                Error::Attribute(format!("'{kind}' object has no attribute '{name}'")).into(),
            );
        }
    })
}

#[cfg(test)]
#[path = "builtins/wire_view_tests.rs"]
mod wire_view_tests;
