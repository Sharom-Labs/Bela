//! Implicit special methods (contract A6.1): what `obj[k]`, `obj[k] = v`,
//! `del obj[k]`, `k in obj` and `len(obj)` do. The instance dict is never
//! consulted: a native instance uses its class's method, a runtime object
//! the runtime's own slot machinery.
use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::{dict, instance, list};

/// Native truth testing: implicit class slots, then builtin container size.
/// None leaves non-object mathematical payloads to their existing protocol.
pub fn native_truth(c: &Ctx<'_>, obj: &Value) -> Result<Option<bool>> {
    if let Some(state) = instance::of(obj) {
        let instance::Split::Native(_, spec, _) = instance::split(&state)? else {
            return Ok(None);
        };
        if let Some(op) = super::class::find_method(spec, "__bool__") {
            let result = super::attr::invoke(c, op, obj.clone(), vec![])?;
            return match result {
                Value::Bool(value) => Ok(Some(value)),
                other => Err(Error::Type(format!(
                    "__bool__ should return bool, returned {}",
                    c.host.type_name(&other)
                ))
                .into()),
            };
        }
        if super::class::find_method(spec, "__len__").is_some() {
            return Ok(Some(len(c, obj)? != 0));
        }
        if let Some(base) = instance::base(obj)? {
            return c.host.truthy(&base).map(Some);
        }
    }
    if dict::of(obj).is_some() || list::of(obj).is_some() || super::set::of(obj).is_some() {
        return Ok(Some(len(c, obj)? != 0));
    }
    Ok(None)
}

fn class_method(c: &Ctx<'_>, obj: &Value, name: &str, args: Vec<Value>) -> Result<Option<Value>> {
    let Some(state) = instance::of(obj) else {
        // Immutable mathematical values expose their shared methods through
        // the same metadata used by explicit attribute lookup (A6.4).
        return match super::value::attribute(c, obj, name)? {
            Some(method) => super::base::construct(c, &method, args, vec![]).map(Some),
            None => Ok(None),
        };
    };
    let (class, spec, _) = match instance::split(&state)? {
        instance::Split::Hosted(view) => {
            // The runtime's own slot machinery on the view.
            let mut args = args.into_iter();
            let mut next = || args.next().unwrap_or(Value::None);
            return Ok(Some(match name {
                "__getitem__" => view.get_item(next())?,
                "__setitem__" => {
                    let (k, v) = (next(), next());
                    view.set_item(k, v)?;
                    Value::None
                }
                "__delitem__" => {
                    view.del_item(next())?;
                    Value::None
                }
                "__contains__" => Value::Bool(view.contains(next())?),
                "__len__" => Value::int(view.len()? as i64),
                _ => unreachable!("slot names are fixed"),
            }));
        }
        instance::Split::Native(class, spec, dict) => (class, spec, dict),
    };
    if let Some(op) = super::class::find_method(spec, name) {
        return super::attr::invoke(c, op, obj.clone(), args).map(Some);
    }
    // A `tuple` subclass's immutable items (A7.3c).
    if let Some(Value::Tuple(items)) = instance::base(obj)? {
        let mut args = args.into_iter();
        let mut next = || args.next().unwrap_or(Value::None);
        let name_of = || -> Result<String> { Ok(class.info()?.name.to_string()) };
        return Ok(Some(match name {
            "__getitem__" => super::tuple::get_item(c, items, &next())?,
            "__setitem__" => {
                return Err(Error::Type(format!(
                    "'{}' object does not support item assignment",
                    name_of()?
                ))
                .into());
            }
            "__delitem__" => {
                return Err(Error::Type(format!(
                    "'{}' object doesn't support item deletion",
                    name_of()?
                ))
                .into());
            }
            "__contains__" => {
                let k = next();
                let mut found = false;
                for v in &items {
                    if super::compare::equal(c, v, &k)? {
                        found = true;
                        break;
                    }
                }
                Value::Bool(found)
            }
            "__len__" => Value::int(items.len() as i64),
            _ => unreachable!("slot names are fixed"),
        }));
    }
    // A `dict`/`list` subclass inherits the builtin slot: its items.
    if let Some(base) = instance::base(obj)? {
        let mut args = args.into_iter();
        let mut next = || args.next().unwrap_or(Value::None);
        return Ok(Some(match name {
            "__getitem__" => get_item(c, &base, &next())?,
            "__setitem__" => {
                let (k, v) = (next(), next());
                set_item(c, &base, k, v)?;
                Value::None
            }
            "__delitem__" => {
                del_item(c, &base, &next())?;
                Value::None
            }
            "__contains__" => Value::Bool(contains(c, &base, &next())?),
            "__len__" => Value::int(len(c, &base)? as i64),
            _ => unreachable!("slot names are fixed"),
        }));
    }
    Err(Error::Type(format!(
        "'{}' object does not support {name}",
        class.info()?.name
    ))
    .into())
}

/// `iter(obj)` for an engine instance: the runtime's own `iter` on a view;
/// natively the class's `__iter__` (an instance attribute never counts).
pub fn iter_instance(c: &Ctx<'_>, obj: &Value) -> Result<Value> {
    if let Some(result) = crate::payload::iter(c, obj) {
        return result;
    }
    let Some(state) = instance::of(obj) else {
        return c.host.iterator(obj);
    };
    let (class, spec) = match instance::split(&state)? {
        instance::Split::Hosted(view) => return view.iterator(),
        instance::Split::Native(class, spec, _) => (class, spec),
    };
    if super::class::find_method(spec, "__iter__").is_none()
        && let Some(base) = instance::base(obj)?
    {
        return super::iter::of(c, &base);
    }
    match super::class::find_method(spec, "__iter__") {
        Some(op) => super::attr::invoke(c, op, obj.clone(), vec![]),
        None => Err(Error::Type(format!("'{}' object is not iterable", class.info()?.name)).into()),
    }
}

fn index(c: &Ctx<'_>, k: &Value) -> Result<i64> {
    // Retained runtime indices (including range's Python ints) use __index__,
    // just as the builtin list slot does; Ctx::index only accepts projections.
    if !c.host.supports_index(k)? {
        return Err(Error::Type(format!(
            "list indices must be integers or slices, not {}",
            c.host.type_name(k)
        ))
        .into());
    }
    c.host.index_integer(k)?.to_i64().ok_or_else(|| {
        Error::Index(format!(
            "cannot fit '{}' into an index-sized integer",
            c.host.type_name(k)
        ))
        .into()
    })
}

pub fn get_item(c: &Ctx<'_>, obj: &Value, k: &Value) -> Result<Value> {
    if let Some(result) = crate::payload::item(c, obj, k) {
        return result;
    }
    if let Some(s) = list::of(obj) {
        if let Value::Slice(slice) = k {
            if let Some(host) = list::host(&s)? {
                return host.call("__getitem__", vec![k.clone()]);
            }
            // Index hooks can mutate the list. Resolve them before taking
            // the snapshot used to clamp the bounds, never under its lock.
            let slice = Value::Slice(std::sync::Arc::new(slice.unpack(c)?));
            let value = crate::indexed::item(c, &Value::List(list::items(&s)?), &slice)?;
            return super::copy::adopt_snapshot(c, value);
        }
        return list::get_item(&s, index(c, k)?);
    }
    if let Some(s) = dict::of(obj) {
        return dict::get_item(c, &s, k);
    }
    if let Some(v) = class_method(c, obj, "__getitem__", vec![k.clone()])? {
        return Ok(v);
    }
    c.host.item_object(c, obj, k)
}

pub fn set_item(c: &Ctx<'_>, obj: &Value, k: Value, v: Value) -> Result<()> {
    if let Some(s) = list::of(obj) {
        return list::set_item(&s, index(c, &k)?, v);
    }
    if let Some(s) = dict::of(obj) {
        return dict::set_item(c, &s, k, v);
    }
    if class_method(c, obj, "__setitem__", vec![k.clone(), v.clone()])?.is_some() {
        return Ok(());
    }
    let mut target = obj.clone();
    c.host.set_item_object(c, &mut target, &k, v)
}

pub fn del_item(c: &Ctx<'_>, obj: &Value, k: &Value) -> Result<()> {
    if let Some(s) = list::of(obj) {
        return list::pop(&s, index(c, k)?).map(drop);
    }
    if let Some(s) = dict::of(obj) {
        return dict::del_item(c, &s, k);
    }
    if class_method(c, obj, "__delitem__", vec![k.clone()])?.is_some() {
        return Ok(());
    }
    c.host.del_item_object(obj, k)
}

pub fn contains(c: &Ctx<'_>, obj: &Value, k: &Value) -> Result<bool> {
    if let Value::Dict(entries) = obj {
        if c.host.exports_containers() {
            return c.host.mapping_contains(obj, k);
        }
        // A raw result packet is still a dictionary, not a linear equality
        // search: hash the query even for an empty mapping.
        let state = dict::new(dict::Flavor::Dict);
        for (key, value) in entries {
            dict::set_item(c, &state, key.clone(), value.clone())?;
        }
        return dict::contains(c, &state, k);
    }
    if let Value::List(items) | Value::Tuple(items) = obj {
        for item in items {
            if super::compare::equal(c, item, k)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    if let Value::Str(text) = obj {
        let key = c.string_value(k).ok_or_else(|| {
            Error::Type(format!(
                "'in <string>' requires string as left operand, not {}",
                c.host.type_name(k)
            ))
        })?;
        return Ok(text.contains(&key));
    }
    if let Some(s) = list::of(obj) {
        for item in list::items(&s)? {
            if super::compare::equal(c, &item, k)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    if let Some(s) = dict::of(obj) {
        return dict::contains(c, &s, k);
    }
    if let Some(s) = super::set::of(obj) {
        return super::set::contains(c, &s, k);
    }
    if let Some((d, kind)) = super::iter::view_of(obj) {
        return super::iter::view_contains(c, &d, kind, k);
    }
    if let Some(v) = class_method(c, obj, "__contains__", vec![k.clone()])? {
        return c.truthy(&v);
    }
    c.host.contains_object(obj, k)
}

pub fn len(c: &Ctx<'_>, obj: &Value) -> Result<usize> {
    if let Some(result) = crate::payload::len(c, obj) {
        return result;
    }
    if let Some(s) = list::of(obj) {
        return list::len(&s);
    }
    if let Some(s) = dict::of(obj) {
        return dict::len(c, &s);
    }
    if let Some(s) = super::set::of(obj) {
        return super::set::len(c, &s);
    }
    if let Some((d, _)) = super::iter::view_of(obj) {
        return dict::len(c, &d);
    }
    if let Some(v) = class_method(c, obj, "__len__", vec![])? {
        // Python's check: a negative length is a ValueError, not a huge one.
        return usize::try_from(c.index(&v, "len")?)
            .map_err(|_| crate::context::readers::value_error("__len__() should return >= 0"));
    }
    c.host.len_object(obj)
}

/// The special-method pair of a binary operator (`"+"` → `__add__`,
/// `__radd__`, `__iadd__`).
fn binary_names(op: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match op {
        "+" => ("__add__", "__radd__", "__iadd__"),
        "-" => ("__sub__", "__rsub__", "__isub__"),
        "*" => ("__mul__", "__rmul__", "__imul__"),
        "/" => ("__truediv__", "__rtruediv__", "__itruediv__"),
        "//" => ("__floordiv__", "__rfloordiv__", "__ifloordiv__"),
        "%" => ("__mod__", "__rmod__", "__imod__"),
        "**" => ("__pow__", "__rpow__", "__ipow__"),
        "@" => ("__matmul__", "__rmatmul__", "__imatmul__"),
        "&" => ("__and__", "__rand__", "__iand__"),
        "|" => ("__or__", "__ror__", "__ior__"),
        "^" => ("__xor__", "__rxor__", "__ixor__"),
        "<<" => ("__lshift__", "__rlshift__", "__ilshift__"),
        ">>" => ("__rshift__", "__rrshift__", "__irshift__"),
        _ => return None,
    })
}

/// The native class of a Native instance (a Hosted view uses its runtime).
fn native_spec(v: &Value) -> Result<Option<&'static super::class::ClassSpec>> {
    let Some(state) = instance::of(v) else {
        return Ok(None);
    };
    Ok(match instance::split(&state)? {
        instance::Split::Native(_, spec, _) => Some(spec),
        instance::Split::Hosted(_) => None,
    })
}

/// `type(v).name(v, other)` from the class (never the instance dict);
/// None when the class has no such method or it returned NotImplemented.
fn try_slot(
    c: &Ctx<'_>,
    spec: Option<&'static super::class::ClassSpec>,
    name: &str,
    receiver: &Value,
    other: &Value,
) -> Result<Option<Value>> {
    let Some(op) = spec.and_then(|s| super::class::find_method(s, name)) else {
        return Ok(None);
    };
    let r = super::attr::invoke(c, op, receiver.clone(), vec![other.clone()])?;
    Ok((!matches!(r, Value::NotImplemented)).then_some(r))
}

/// `a op b` when either operand is a Native instance (CPython's
/// `binary_op1`): `a.__op__(b)`, then `b.__rop__(a)`, the reflected method
/// first when `type(b)` is a proper subclass of `type(a)`; a `TypeError`
/// when both decline. None when neither operand is a Native instance.
pub fn binary(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Option<Value>> {
    // Native mutable lists retain list identity, rather than becoming scalar
    // expression operands. Hosted operators stay with their runtime.
    if op == "+" {
        let items = |value: &Value| -> Result<Option<Vec<Value>>> {
            if let Value::List(items) = value {
                return Ok(Some(items.clone()));
            }
            if let Some(state) = list::of(value)
                && list::host(&state)?.is_none()
            {
                return list::items(&state).map(Some);
            }
            Ok(None)
        };
        if let (Some(mut left), Some(right)) = (items(a)?, items(b)?) {
            left.extend(right);
            return Ok(Some(Value::Shared(list::new(left).object())));
        }
    }
    let Some((forward, reflected, _)) = binary_names(op) else {
        return Ok(None);
    };
    let (left, right) = (native_spec(a)?, native_spec(b)?);
    if left.is_none() && right.is_none() {
        return Ok(None);
    }
    let subclass_first = match (left, right) {
        (Some(l), Some(r)) => {
            !std::ptr::eq(l, r)
                && super::class::mro(r).skip(1).any(|s| std::ptr::eq(s, l))
                && super::class::find_method(r, reflected).is_some()
        }
        _ => false,
    };
    let same = matches!((left, right), (Some(l), Some(r)) if std::ptr::eq(l, r));
    let attempts: Vec<(
        Option<&'static super::class::ClassSpec>,
        &str,
        &Value,
        &Value,
    )> = if subclass_first {
        vec![(right, reflected, b, a), (left, forward, a, b)]
    } else if same {
        // Same type: CPython does not try the reflected slot.
        vec![(left, forward, a, b)]
    } else {
        vec![(left, forward, a, b), (right, reflected, b, a)]
    };
    for (spec, name, receiver, other) in attempts {
        if let Some(r) = try_slot(c, spec, name, receiver, other)? {
            return Ok(Some(r));
        }
    }
    let kind = |v: &Value| -> Result<String> {
        Ok(match instance::of(v) {
            Some(s) => instance::class(&s)?.info()?.name.to_string(),
            None => c.host.type_name(v),
        })
    };
    Err(Error::Type(format!(
        "unsupported operand type(s) for {op}: '{}' and '{}'",
        kind(a)?,
        kind(b)?
    ))
    .into())
}

/// `a op= b` with a Native instance on the left: `a.__iop__(b)`, else the
/// binary operation (CPython's `binary_iop1`). None when neither operand is
/// a Native instance.
pub fn inplace(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Option<Value>> {
    let Some((_, _, in_place)) = binary_names(op) else {
        return Ok(None);
    };
    if let Some(r) = try_slot(c, native_spec(a)?, in_place, a, b)? {
        return Ok(Some(r));
    }
    let r = binary(c, op, a, b);
    match r {
        Err(crate::NativeError::Core(Error::Type(m))) if m.starts_with("unsupported operand") => {
            Err(Error::Type(m.replacen(&format!("for {op}:"), &format!("for {op}=:"), 1)).into())
        }
        r => r,
    }
}

/// `op v` (`"-"`, `"+"`, `"~"`, `"abs"`) when `v` is a Native instance:
/// `type(v).__neg__(v)` (`__pos__`, `__invert__`, `__abs__`) from the class,
/// else CPython's `bad operand type for unary -: 'X'`. None for any other
/// value (contract A6.5).
pub fn unary(c: &Ctx<'_>, op: &str, v: &Value) -> Result<Option<Value>> {
    let name = match op {
        "-" => "__neg__",
        "+" => "__pos__",
        "~" => "__invert__",
        "abs" => "__abs__",
        _ => return Ok(None),
    };
    let Some(spec) = native_spec(v)? else {
        return Ok(None);
    };
    if let Some(method) = super::class::find_method(spec, name) {
        return super::attr::invoke(c, method, v.clone(), vec![]).map(Some);
    }
    let kind = match instance::of(v) {
        Some(s) => instance::class(&s)?.info()?.name.to_string(),
        None => c.host.type_name(v),
    };
    Err(Error::Type(if op == "abs" {
        format!("bad operand type for abs(): '{kind}'")
    } else {
        format!("bad operand type for unary {op}: '{kind}'")
    })
    .into())
}

#[cfg(test)]
#[path = "slot/raw_dict_membership_tests.rs"]
mod raw_dict_membership_tests;
