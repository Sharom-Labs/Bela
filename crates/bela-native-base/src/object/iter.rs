//! Native iterators and live dict views (A8 rows 23 and 24).
//!
//! Each iterator follows CPython's own algorithm on the CPython-shaped
//! native table (`dict::Entries`):
//! - dict: remember the used size and the remaining count; a size change
//!   raises `dictionary changed size during iteration` (sticky); an entry
//!   found when none was expected raises `dictionary keys changed during
//!   iteration` (then exhausted);
//! - OrderedDict: any structural change since creation raises
//!   `OrderedDict mutated during iteration` once, then the iterator is
//!   exhausted; value replacement and no-op moves are not changes;
//! - list: by index, continuing to a grown end; exhaustion is sticky.
//!
//! Hosted containers iterate with the runtime's own iterator.
use crate::shared::Shared;
use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::{Store, dict, list, poisoned};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Keys,
    Values,
    Items,
}
impl Kind {
    fn project(self, k: Value, v: Value) -> Value {
        match self {
            Kind::Keys => k,
            Kind::Values => v,
            Kind::Items => Value::Tuple(vec![k, v]),
        }
    }
    fn method(self) -> &'static str {
        match self {
            Kind::Keys => "keys",
            Kind::Values => "values",
            Kind::Items => "items",
        }
    }
}

/// A live view of a dict (`d.keys()`, `d.values()`, `d.items()`).
pub struct View {
    pub dict: dict::State,
    pub kind: Kind,
}

pub static VIEW_PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "object",
    repr: Some(|object, c| view_repr(c, object)),
    len: Some(|object, c| {
        let view = object.typed::<View>().expect("view payload");
        let d = view.lock().map_err(poisoned)?.dict.clone();
        dict::len(c, &d)
    }),
    ..crate::protocols::Protocols::EMPTY
};

pub fn view(d: &dict::State, kind: Kind) -> Value {
    let name = match kind {
        Kind::Keys => "dict_keys",
        Kind::Values => "dict_values",
        Kind::Items => "dict_items",
    };
    Value::Shared(
        Shared::with_protocols(
            name,
            &VIEW_PROTOCOLS,
            View {
                dict: d.clone(),
                kind,
            },
        )
        .object(),
    )
}

pub fn view_of(value: &Value) -> Option<(dict::State, Kind)> {
    let Value::Shared(o) = value else {
        return None;
    };
    let state = o.typed::<View>()?;
    let guard = state.lock().ok()?;
    Some((guard.dict.clone(), guard.kind))
}

fn view_repr(c: &Ctx<'_>, object: &crate::shared::SharedObject) -> Result<String> {
    // CPython's `dictview_repr` prints a recursive view as `...`.
    super::repr::guarded(object.identity(), "...", || view_repr_body(c, object))
}

fn view_repr_body(c: &Ctx<'_>, object: &crate::shared::SharedObject) -> Result<String> {
    let (d, kind) = view_of(&Value::Shared(object.clone())).expect("view payload");
    let prefix = if dict::flavor(&d)? == dict::Flavor::OrderedDict {
        "odict"
    } else {
        "dict"
    };
    let mut body = Vec::new();
    for (k, v) in dict::items(c, &d)? {
        body.push(super::repr::of(c, &kind.project(k, v))?);
    }
    Ok(format!("{prefix}_{}([{}])", kind.method(), body.join(", ")))
}

/// `x in view`.
pub fn view_contains(c: &Ctx<'_>, d: &dict::State, kind: Kind, x: &Value) -> Result<bool> {
    match kind {
        Kind::Keys => dict::contains(c, d, x),
        Kind::Values => {
            for (_, v) in dict::items(c, d)? {
                if super::compare::equal(c, &v, x)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        Kind::Items => {
            let Value::Tuple(pair) = x else {
                return Ok(false);
            };
            if pair.len() != 2 || !dict::contains(c, d, &pair[0])? {
                return Ok(false);
            }
            super::compare::equal(c, &dict::get_item(c, d, &pair[0])?, &pair[1])
        }
    }
}

fn runtime(message: &str) -> crate::NativeError {
    Error::Runtime(message.into()).into()
}

/// `iter(value)`: an engine list, dict, view or instance by its own
/// iteration slot; anything else (a runtime object, a snapshot sequence) by
/// the host's `iter`.
pub fn of(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Some(s) = super::set::of(value) {
        return super::set::iterator(&s);
    }
    if super::instance::of(value).is_some() {
        // Type-slot lookup (`iter(obj)` ignores an instance `__iter__`).
        return super::slot::iter_instance(c, value);
    }
    if let Some(l) = list::of(value) {
        if let Some(h) = list::host(&l)? {
            return h.iterator();
        }
        return Ok(list_iter(l));
    }
    if let Some(d) = dict::of(value) {
        return dict_iter(&d, Kind::Keys);
    }
    if let Some((d, kind)) = view_of(value) {
        return dict_iter(&d, kind);
    }
    if let Some(method) = super::value::attribute(c, value, "__iter__")? {
        return super::base::construct(c, &method, vec![], vec![]);
    }
    c.host.iterator(value)
}

/// A list iterator ([`super::generator::list_iterator`]): by index,
/// continuing to a grown end; exhaustion is sticky and releases the list.
/// After the list is exported it continues on the runtime's list at the
/// same index, as CPython's list iterator would on the same list.
fn list_iter(l: list::State) -> Value {
    super::generator::list_iterator(Some(l), 0)
}

/// A live native iterator over a dict: while it lives the dict is not
/// published (contract A2.3 cannot hand a CPython dict iterator our table
/// position), so export reports it instead of revoking the iterator.
struct Live(dict::State);
impl Drop for Live {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.0.lock() {
            guard.gate.live_iterators -= 1;
        }
    }
}

fn dict_iter(d: &dict::State, kind: Kind) -> Result<Value> {
    // One lock acquisition decides Native versus Hosted (no re-entry with
    // the lock held).
    // The live iterator is registered in the same lock acquisition (export
    // checks the count at collection and under its commit locks).
    let decided = {
        let mut guard = d.lock().map_err(poisoned)?;
        let registered = matches!(guard.store, Store::Native(_));
        if registered {
            guard.gate.live_iterators += 1;
        }
        match &guard.store {
            Store::Hosted(h) => Err(h.clone()),
            Store::Native(e) => Ok((
                guard.flavor == dict::Flavor::OrderedDict,
                e.len(),
                guard.gate.shape,
                e.next_live(0).map(|(_, k, _)| k),
            )),
        }
    };
    let (ordered, used, shape, first) = match decided {
        Err(h) => return h.iterator(kind.method()),
        Ok(decided) => decided,
    };
    let mut live = Some(Live(d.clone()));
    if ordered {
        return Ok(odict_iter(live, kind, shape, first));
    }
    let mut di_used = Some(used);
    let mut remaining = used;
    let mut position = 0;
    let name = match kind {
        Kind::Keys => "dict_keyiterator",
        Kind::Values => "dict_valueiterator",
        Kind::Items => "dict_itemiterator",
    };
    Ok(super::generator::builtin(
        name,
        Box::new(move || {
            let Some(owner) = live.as_ref() else {
                return Ok(None);
            };
            let guard = owner.0.lock().map_err(poisoned)?;
            let Store::Native(e) = &guard.store else {
                return Err(runtime("dict was exported during native iteration"));
            };
            if di_used != Some(e.len()) {
                di_used = None; // sticky, as CPython's `di_used = -1`
                return Err(runtime("dictionary changed size during iteration"));
            }
            let next = e.next_live(position);
            drop(guard);
            match next {
                None => {
                    live = None;
                    Ok(None)
                }
                Some((i, k, v)) => {
                    if remaining == 0 {
                        live = None;
                        return Err(runtime("dictionary keys changed during iteration"));
                    }
                    position = i + 1;
                    remaining -= 1;
                    Ok(Some(kind.project(k, v)))
                }
            }
        }),
    ))
}

/// CPython's `odictiter_nextkey`: the iterator holds the next key; a
/// logical end (no current key) is checked before any mutation check.
fn odict_iter(mut live: Option<Live>, kind: Kind, shape: u64, first: Option<Value>) -> Value {
    let mut current = first;
    super::generator::builtin(
        "odict_iterator",
        Box::new(move || {
            let (Some(owner), Some(key)) = (live.as_ref(), current.clone()) else {
                live = None;
                return Ok(None);
            };
            let guard = owner.0.lock().map_err(poisoned)?;
            let Store::Native(e) = &guard.store else {
                return Err(runtime("dict was exported during native iteration"));
            };
            if guard.gate.shape != shape {
                drop(guard);
                live = None;
                current = None;
                return Err(runtime("OrderedDict mutated during iteration"));
            }
            let found = e.position_of(&key);
            let step = found.map(|i| {
                let (_, k, v) = e.next_live(i).expect("a live entry");
                (k, v, e.next_live(i + 1).map(|(_, k, _)| k))
            });
            drop(guard);
            let Some((k, v, next)) = step else {
                live = None;
                current = None;
                return Err(super::key_error(&key));
            };
            current = next;
            if current.is_none() {
                live = None;
            }
            Ok(Some(kind.project(k, v)))
        }),
    )
}

/// `list(iter(v))`: the items `iter(v)` yields, drawn one at a time (an
/// engine iterator natively, the runtime's own for a runtime object).
/// Read a genuine immutable tuple without acquiring an iterator. Do not export
/// arbitrary native owners just to ask the runtime for their tuple shape.
pub fn exact_tuple_items(c: &Ctx<'_>, value: &Value) -> Result<Option<Vec<Value>>> {
    match value {
        Value::Tuple(items) => Ok(Some(items.clone())),
        Value::Foreign(_) => c.host.exact_tuple_items(value),
        _ => Ok(None),
    }
}

pub fn items(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    if let Some(items) = exact_tuple_items(c, v)? {
        return Ok(items);
    }
    let it = of(c, v)?;
    let mut out = Vec::new();
    loop {
        let next = match &it {
            Value::Iter(f) => (f.lock().map_err(poisoned)?)()?,
            _ => c.host.next_object(&it)?,
        };
        match next {
            Some(item) => out.push(item),
            None => return Ok(out),
        }
    }
}

/// `reversed(v)` (G18+): the runtime's live `reversed` when a
/// runtime exists. Natively: a Native instance's class `__reversed__`, else
/// its `__len__`/`__getitem__` sequence protocol; a `list_reverseiterator`
/// over an engine list (live: by index from the end, stopping once the
/// index passes a shrunk end); `reversed` over tuples and strings;
/// `dict_reversekeyiterator` over a dict's keys; otherwise CPython's
/// `'X' object is not reversible`.
pub fn reversed(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        let f = c.host.module_value("builtins", "reversed", Value::None)?;
        return c.host.call_object(&f, vec![value.clone()]);
    }
    let not_reversible = || -> crate::NativeError {
        Error::Type(format!(
            "'{}' object is not reversible",
            c.host.type_name(value)
        ))
        .into()
    };
    if let Some(state) = super::instance::of(value) {
        let spec = super::instance::spec(&state)?;
        if let Some(op) = super::class::find_method(spec, "__reversed__") {
            return super::attr::invoke(c, op, value.clone(), vec![]);
        }
        let (Some(_), Some(getitem)) = (
            super::class::find_method(spec, "__len__"),
            super::class::find_method(spec, "__getitem__"),
        ) else {
            if let Some(base) = super::instance::base(value)? {
                return reversed(c, &base);
            }
            if let Some(items) = super::tuple::items(value)? {
                return Ok(sequence_reversed("reversed", items));
            }
            return Err(not_reversible());
        };
        let n = super::slot::len(c, value)?;
        let owner = value.clone();
        let mut index = n as i64 - 1;
        let mut done = false;
        return Ok(super::generator::builtin(
            "reversed",
            Box::new(move || {
                if done || index < 0 {
                    done = true;
                    return Ok(None);
                }
                let ctx = crate::protocols::native_ctx();
                let item =
                    super::attr::invoke(&ctx, getitem, owner.clone(), vec![Value::int(index)]);
                match item {
                    Ok(item) => {
                        index -= 1;
                        Ok(Some(item))
                    }
                    Err(e) => {
                        done = true;
                        // IndexError/StopIteration end it, as CPython's
                        // `reversed_next`.
                        match &e {
                            crate::NativeError::Core(Error::Index(_)) => Ok(None),
                            _ => Err(e),
                        }
                    }
                }
            }),
        ));
    }
    if let Some(l) = list::of(value) {
        if let Some(h) = list::host(&l)? {
            let object = h.object()?;
            return c.host.call_object(
                &c.host.module_value("builtins", "reversed", Value::None)?,
                vec![object],
            );
        }
        let mut owner = Some(l.clone());
        let mut index = list::len(&l)? as i64 - 1;
        return Ok(super::generator::builtin(
            "list_reverseiterator",
            Box::new(move || {
                let Some(l) = owner.clone() else {
                    return Ok(None);
                };
                if index >= 0 && (index as usize) < list::len(&l)? {
                    let item = list::get_item(&l, index)?;
                    index -= 1;
                    return Ok(Some(item));
                }
                owner = None;
                Ok(None)
            }),
        ));
    }
    match value {
        Value::List(items) => return Ok(sequence_reversed("list_reverseiterator", items.clone())),
        Value::Tuple(items) => return Ok(sequence_reversed("reversed", items.clone())),
        Value::Expr(e)
            if matches!(
                e.node(),
                bela_core::Node::Compound(bela_core::Compound::Tuple, _)
            ) =>
        {
            return Ok(sequence_reversed(
                "reversed",
                e.args().iter().cloned().map(Value::Expr).collect(),
            ));
        }
        Value::Bytes(bytes) => {
            return Ok(sequence_reversed(
                "reversed",
                bytes.iter().map(|b| Value::int(i64::from(*b))).collect(),
            ));
        }
        Value::Str(s) => {
            let chars = s.chars().map(|ch| Value::str(&ch.to_string())).collect();
            return Ok(sequence_reversed("reversed", chars));
        }
        _ => {}
    }
    if let Some(d) = dict::of(value) {
        let keys = dict::items(c, &d)?.into_iter().map(|(k, _)| k).collect();
        return Ok(sequence_reversed("dict_reversekeyiterator", keys));
    }
    Err(not_reversible())
}

fn sequence_reversed(name: &'static str, items: Vec<Value>) -> Value {
    let mut items = items;
    super::generator::builtin(name, Box::new(move || Ok(items.pop())))
}
