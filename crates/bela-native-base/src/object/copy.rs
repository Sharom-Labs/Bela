//! `copy.copy` and `copy.deepcopy` of engine objects for native callers
//! (contract A7.4): the default object protocol, one memo keyed by engine
//! identity. Python copies its own objects with its own protocols.
use crate::payload::{CopyMemo, CopyMode};

use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::{dict, instance, list, set};

mod reduce;

/// Native copying of a runtime-backed container is refused until the whole
/// copy can be delegated to the runtime with one memo (contract A7.4).
fn reject_hosted(value: &Value) -> Result<()> {
    let hosted = match (dict::of(value), list::of(value), set::of(value)) {
        (Some(d), _, _) => dict::host(&d)?.is_some(),
        (_, Some(l), _) => list::host(&l)?.is_some(),
        (_, _, Some(s)) => set::host(&s)?.is_some(),
        _ => false,
    };
    if hosted {
        return Err(Error::Unsupported(
            "copying a Python-backed container natively is not supported yet".into(),
        )
        .into());
    }
    Ok(())
}

/// `copy.copy(value)`.
pub fn shallow(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if owner_copy(value) {
        return crate::payload::copy(c, value, CopyMode::Shallow, &mut CopyMemo::default());
    }
    if let Some(state) = instance::of(value)
        && let Some(view) = instance::view(&state)?
    {
        return view.copy(false);
    }
    reject_hosted(value)?;
    // `attrgetter.__reduce__`: a distinct getter of the same names (G23).
    if let Some(names) = super::attrgetter::attrgetter_of(value) {
        return Ok(super::attrgetter::attrgetter_value(names));
    }
    if let Some(state) = instance::of(value) {
        if let Some(copy) = reduce::copy(c, value, &state, None)? {
            return Ok(copy);
        }
        if let Some(copy) = basic_copy(c, &state)? {
            return Ok(copy);
        }
        if let Some(copy) = protocol_copy(c, value, &state, None)? {
            return Ok(copy);
        }
        let (class, spec, d) = instance::parts(&state)?;
        let copy = instance::new(spec, class);
        if instance::has_dict(spec) {
            let fresh = instance::dict(&copy)?;
            for (k, v) in dict::items(c, &d)? {
                dict::set_item(c, &fresh, k, v)?;
            }
        }
        for (i, v) in instance::slots(&state)?.into_iter().enumerate() {
            instance::set_slot(&copy, i, v)?;
        }
        if let Some(base) = instance::base(value)? {
            instance::set_base(&copy, shallow(c, &base)?)?;
        }
        return Ok(Value::Shared(copy.object()));
    }
    if let Some(state) = dict::of(value) {
        let copy = empty_like(&state)?;
        for (k, v) in dict::items(c, &state)? {
            dict::set_item(c, &copy, k, v)?;
        }
        return Ok(Value::Shared(copy.object()));
    }
    if let Some(state) = list::of(value) {
        return Ok(Value::Shared(list::new(list::items(&state)?).object()));
    }
    if let Some(state) = set::of(value) {
        return set::copy(c, &state);
    }
    if let Value::Iter(cell) = value {
        return super::generator::copy(c, cell, None);
    }
    reject_or_keep(value)
}

/// An empty dict of `state`'s flavor; a `defaultdict` keeps its factory
/// (`defaultdict.copy` and `__reduce__` pass the same factory object, and
/// `deepcopy` of a function or class is itself).
fn empty_like(state: &dict::State) -> Result<dict::State> {
    Ok(match dict::flavor(state)? {
        dict::Flavor::DefaultDict => dict::new_default(dict::default_factory(state)?),
        flavor => dict::new(flavor),
    })
}

fn reject_or_keep(value: &Value) -> Result<Value> {
    // Python functions are atomic for both copy modes: their globals and
    // closure cells are shared, not recursively copied with the enclosing
    // object's state. The native function descriptor has the same policy.
    if super::callable::function_of(value).is_some() {
        return Ok(value.clone());
    }
    match value {
        Value::Foreign(_) => {
            Err(Error::Unsupported("copying a runtime object without its runtime".into()).into())
        }
        Value::Shared(o) => Err(Error::Unsupported(format!(
            "copying an engine '{}' object natively",
            o.kind()
        ))
        .into()),
        other => Ok(other.clone()),
    }
}

/// `copy.deepcopy(value)`.
pub fn deep(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Some(state) = instance::of(value)
        && let instance::Split::Hosted(view) = instance::split(&state)?
    {
        // A Python root is copied whole by Python, with one runtime memo.
        return view.copy(true);
    }
    deep_with(c, value, &mut CopyMemo::default())
}

/// `copy.deepcopy(value, memo)` inside a running deep copy.
pub fn deep_in(c: &Ctx<'_>, value: &Value, memo: &mut CopyMemo) -> Result<Value> {
    deep_with(c, value, memo)
}

fn deep_with(c: &Ctx<'_>, value: &Value, memo: &mut CopyMemo) -> Result<Value> {
    if owner_copy(value) {
        return crate::payload::copy(c, value, CopyMode::Deep, memo);
    }
    if let Value::Shared(o) = value
        && let Some(done) = memo.runtime.get(&o.identity())
    {
        return Ok(done.clone());
    }
    if let Some(names) = super::attrgetter::attrgetter_of(value) {
        let copy = super::attrgetter::attrgetter_value(names);
        if let Value::Shared(o) = value {
            memo.runtime.insert(o.identity(), copy.clone());
        }
        return Ok(copy);
    }
    if let Some(state) = instance::of(value)
        && instance::view(&state)?.is_some()
    {
        // A Python object inside a native graph: per-leaf runtime copies
        // would each have their own memo and split shared Python children
        // (contract A7.4), so this is refused until the whole graph can be
        // delegated with one runtime memo.
        return Err(Error::Unsupported(
            "deep-copying a Python object inside a native graph is not supported yet".into(),
        )
        .into());
    }
    if let Some(state) = instance::of(value) {
        if let Some(copy) = reduce::copy(c, value, &state, Some(memo))? {
            return Ok(copy);
        }
        // The instance dict is a node of the same memo (checkpoint C code
        // review §4): the shell is memoized first, then its dict is the
        // memoized copy of the source dict, whichever was reached first.
        if let Some(copy) = basic_copy(c, &state)? {
            memo.runtime.insert(state.object().identity(), copy.clone());
            return Ok(copy);
        }
        if let Some(copy) = protocol_copy(c, value, &state, Some(memo))? {
            return Ok(copy);
        }
        let (class, spec, d) = instance::parts(&state)?;
        let copy = instance::new(spec, class);
        let handle = Value::Shared(copy.object());
        memo.runtime
            .insert(state.object().identity(), handle.clone());
        if instance::has_dict(spec) {
            let copied = deep_with(c, &Value::Shared(d.object()), memo)?;
            let copied = dict::of(&copied)
                .ok_or_else(|| Error::Type("an instance dict copies to a dict".into()))?;
            instance::set_dict(&copy, copied)?;
        }
        for (i, v) in instance::slots(&state)?.into_iter().enumerate() {
            let v = v.map(|v| deep_with(c, &v, memo)).transpose()?;
            instance::set_slot(&copy, i, v)?;
        }
        if let Some(base) = instance::base(value)? {
            instance::set_base(&copy, deep_with(c, &base, memo)?)?;
        }
        return Ok(handle);
    }
    reject_hosted(value)?;
    if let Some(state) = dict::of(value) {
        let copy = empty_like(&state)?;
        let handle = Value::Shared(copy.object());
        memo.runtime
            .insert(state.object().identity(), handle.clone());
        for (k, v) in dict::items(c, &state)? {
            let (k, v) = (deep_with(c, &k, memo)?, deep_with(c, &v, memo)?);
            dict::set_item(c, &copy, k, v)?;
        }
        return Ok(handle);
    }
    if let Some(state) = list::of(value) {
        let copy = list::new(Vec::new());
        let handle = Value::Shared(copy.object());
        memo.runtime
            .insert(state.object().identity(), handle.clone());
        for item in list::items(&state)? {
            list::append(&copy, deep_with(c, &item, memo)?)?;
        }
        return Ok(handle);
    }
    if let Some(state) = set::of(value) {
        // `__reduce__`: `set(list(s))`, the items deep-copied in order.
        let mut items = Vec::new();
        for item in set::items(c, &state)? {
            items.push(deep_with(c, &item, memo)?);
        }
        let copy = Value::Shared(set::from_items(c, set::flavor(&state)?, items)?.object());
        memo.runtime.insert(state.object().identity(), copy.clone());
        return Ok(copy);
    }
    match value {
        Value::Iter(cell) => super::generator::copy(c, cell, Some(memo)),
        Value::Tuple(items) => Ok(Value::Tuple(
            items
                .iter()
                .map(|v| deep_with(c, v, memo))
                .collect::<Result<_>>()?,
        )),
        other => reject_or_keep(other),
    }
}

/// A C caller's snapshot containers become engine containers when stored
/// (as Python stores the list object it was given), recursively.
pub fn adopt_snapshot(c: &Ctx<'_>, value: Value) -> Result<Value> {
    Ok(match value {
        Value::List(items) => Value::Shared(
            list::new(
                items
                    .into_iter()
                    .map(|v| adopt_snapshot(c, v))
                    .collect::<Result<_>>()?,
            )
            .object(),
        ),
        Value::Dict(items) => {
            let state = dict::new(dict::Flavor::Dict);
            for (k, v) in items {
                dict::set_item(c, &state, k, adopt_snapshot(c, v)?)?;
            }
            Value::Shared(state.object())
        }
        Value::Tuple(items) => Value::Tuple(
            items
                .into_iter()
                .map(|v| adopt_snapshot(c, v))
                .collect::<Result<_>>()?,
        ),
        Value::Set(items) => adopted_set(c, set::Flavor::Set, items)?,
        Value::FrozenSet(items) => adopted_set(c, set::Flavor::FrozenSet, items)?,
        other => other,
    })
}

fn adopted_set(c: &Ctx<'_>, flavor: set::Flavor, items: Vec<Value>) -> Result<Value> {
    let items = items
        .into_iter()
        .map(|v| adopt_snapshot(c, v))
        .collect::<Result<_>>()?;
    Ok(Value::Shared(set::from_items(c, flavor, items)?.object()))
}

/// `copy`/`deepcopy` of a Basic-backed instance: `Basic.__reduce_ex__` is
/// `copyreg.__newobj__(cls, *self.args)` with no state (`Basic.__getstate__`
/// is None): the class's `__new__` on the same arguments (its defaults,
/// e.g. a Quaternion's `_norm = None`), no `__init__`.
/// `copy.copy`/`copy.deepcopy` of a plain native instance whose class
/// takes part in the copy protocol (contract A7.4, G8): its own `__copy__`;
/// otherwise `object.__reduce_ex__`'s reconstruction,
/// `cls.__new__(cls, *self.__getnewargs__())` (no arguments without
/// `__getnewargs__`, so a `__new__` that requires them fails as in Python),
/// then the state (`__getstate__()`, else the instance dict and slots)
/// through `__setstate__` or into the new instance. None for a class with
/// none of these hooks (the plain copy applies). `memo` is the deep-copy
/// memo; a class `__deepcopy__` needs a runtime memo and is refused.
fn protocol_copy(
    c: &Ctx<'_>,
    value: &Value,
    state: &instance::State,
    mut memo: Option<&mut CopyMemo>,
) -> Result<Option<Value>> {
    let (class, spec, d) = instance::parts(state)?;
    let find = |name| super::class::find_method(spec, name);
    if memo.is_none()
        && let Some(op) = find("__copy__")
    {
        return super::attr::invoke(c, op, value.clone(), vec![]).map(Some);
    }
    if memo.is_some() && find("__deepcopy__").is_some() {
        return Err(Error::Unsupported(
            "a class __deepcopy__ natively (it needs a runtime memo)".into(),
        )
        .into());
    }
    let hooks = ["__new__", "__getnewargs__", "__getstate__", "__setstate__"];
    let tuple = super::tuple::layout(spec).is_some();
    if !tuple && hooks.iter().all(|h| find(h).is_none()) {
        return Ok(None);
    }
    let mut args = match find("__getnewargs__") {
        Some(op) => {
            let r = super::attr::invoke(c, op, value.clone(), vec![])?;
            match r {
                Value::Tuple(items) => items,
                v => {
                    return Err(Error::Type(format!(
                        "__getnewargs__ should return a tuple, not '{}'",
                        c.host.type_name(&v)
                    ))
                    .into());
                }
            }
        }
        // A tuple subclass's inherited `__getnewargs__`: its items.
        None if tuple => super::tuple::items(value)?.unwrap_or_default(),
        None => Vec::new(),
    };
    if let Some(memo) = memo.as_deref_mut() {
        args = args
            .iter()
            .map(|a| deep_with(c, a, memo))
            .collect::<Result<_>>()?;
    }
    let cls = Value::ClassIdentity(class.clone());
    let copy = match find("__new__") {
        Some(new) => {
            let positional = std::iter::once(cls.clone()).chain(args).collect();
            let bound = crate::bind(new, positional, std::iter::empty::<(&str, Value)>())?;
            new.run(c, &bound)?
        }
        None if tuple => {
            let positional: Vec<Value> = std::iter::once(cls.clone()).chain(args).collect();
            super::tuple::new(c, &positional, &[])?
        }
        None if args.is_empty() => Value::Shared(instance::new(spec, class).object()),
        None => {
            return Err(Error::Type(format!("{}() takes no arguments", spec.name)).into());
        }
    };
    if let Some(memo) = memo.as_deref_mut()
        && let Value::Shared(o) = value
    {
        memo.runtime.insert(o.identity(), copy.clone());
    }
    // The state: `__getstate__()`, else the instance dict.
    let mut st = match find("__getstate__") {
        Some(op) => super::attr::invoke(c, op, value.clone(), vec![])?,
        None if instance::has_dict(spec) => Value::Shared(d.object()),
        None => Value::None,
    };
    if let Some(memo) = memo.as_deref_mut() {
        st = deep_with(c, &st, memo)?;
    }
    if let Some(op) = find("__setstate__") {
        super::attr::invoke(c, op, copy.clone(), vec![st])?;
    } else if let Some(items) = dict::of(&st)
        && let Some(target) = instance::of(&copy)
    {
        // `y.__dict__.update(state)`, no `__setattr__`.
        let fresh = instance::dict(&target)?;
        for (k, v) in dict::items(c, &items)? {
            dict::set_item(c, &fresh, k, v)?;
        }
    }
    if let Some(target) = instance::of(&copy) {
        for (i, v) in instance::slots(state)?.into_iter().enumerate() {
            let v = match (v, memo.as_deref_mut()) {
                (Some(v), Some(memo)) => Some(deep_with(c, &v, memo)?),
                (v, _) => v,
            };
            if v.is_some() {
                instance::set_slot(&target, i, v)?;
            }
        }
    }
    Ok(Some(copy))
}

fn basic_copy(c: &Ctx<'_>, state: &instance::State) -> Result<Option<Value>> {
    let Some(node) = instance::node(state)? else {
        return Ok(None);
    };
    let (class, spec, _) = instance::parts(state)?;
    let args: Vec<Value> = match instance::raw_args(state)? {
        Some(raw) => raw,
        None => node.args().iter().cloned().map(Value::Expr).collect(),
    };
    Ok(Some(match super::class::find_method(spec, "__new__") {
        Some(new) => {
            let positional = std::iter::once(Value::ClassIdentity(class))
                .chain(args)
                .collect();
            let bound = crate::bind(new, positional, std::iter::empty::<(&str, Value)>())?;
            new.run(c, &bound)?
        }
        None => super::class::basic_new(c, spec, &class, &args)?,
    }))
}

// New owner objects and the existing container/iterator copier share one memo.
// Old opaque Shared objects retain their pre-existing rejection behavior.
fn owner_copy(value: &Value) -> bool {
    matches!(value, Value::Payload(_))
        || matches!(value, Value::Shared(object) if object.owner_facts().is_some())
}
pub(crate) fn with_owner_memo(
    c: &Ctx<'_>,
    value: &Value,
    mode: CopyMode,
    memo: &mut CopyMemo,
) -> Result<Value> {
    match mode {
        CopyMode::Shallow => shallow(c, value),
        CopyMode::Deep => deep_with(c, value, memo),
    }
}

#[cfg(test)]
#[path = "copy/tests.rs"]
mod tests;
