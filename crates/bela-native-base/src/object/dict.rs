//! Engine-owned `dict`, `OrderedDict` and `defaultdict` (contracts
//! A2.1–A2.6; `defaultdict`: A7.8).
//!
//! A dict is Native (engine entries, hashed index) until it is exported to
//! a runtime, then Hosted (the runtime's own dict is the only store). Every
//! mutation bumps `generation` (publication); `shape` follows CPython's iterator
//! invalidation. Native key equality is pure engine code (A2.4), so lookups
//! run under the lock; displaced values are dropped after unlocking.
use std::collections::HashMap;
use std::sync::Arc;

use crate::shared::Shared;
use crate::{Ctx, Result, Value};

use super::{Store, gate, key, key_error, poisoned};

/// Which builtin mapping class the dict is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavor {
    Dict,
    OrderedDict,
    /// `collections.defaultdict`: a dict whose `d[k]` of a missing key
    /// calls its `default_factory` (contract A7.8).
    DefaultDict,
}
impl Flavor {
    pub const fn kind(self) -> &'static str {
        match self {
            Flavor::Dict => "dict",
            Flavor::OrderedDict => "OrderedDict",
            Flavor::DefaultDict => "defaultdict",
        }
    }
}

/// A runtime's builtin dict, once it is the authoritative store. Each method
/// is one whole runtime operation, raising the runtime's own exceptions;
/// implementations take the runtime lease themselves (A4.2).
pub trait HostMap: Send + Sync + std::fmt::Debug {
    fn len(&self) -> Result<usize>;
    fn get_item(&self, key: &Value) -> Result<Value>;
    /// Runtime result projected as a canonical engine view for a caller
    /// without that runtime. Hosted owners retain the original object.
    fn get_native_item(&self, key: &Value) -> Result<Value> {
        self.get_item(key)
    }
    fn contains(&self, key: &Value) -> Result<bool>;
    fn set_item(&self, key: Value, value: Value) -> Result<()>;
    fn del_item(&self, key: &Value) -> Result<()>;
    fn get(&self, key: &Value, default: Value) -> Result<Value>;
    /// One builtin dictionary lookup, distinguishing absence from a stored
    /// None without translating/catching a caller's KeyError.
    fn get_optional(&self, _key: &Value) -> Result<Option<Value>> {
        Err(
            bela_core::Error::Unsupported("optional dictionary lookup on this store".into())
                .into(),
        )
    }
    fn pop(&self, key: &Value, default: Option<Value>) -> Result<Value>;
    fn popitem(&self, last: bool) -> Result<(Value, Value)>;
    fn move_to_end(&self, key: &Value, last: bool) -> Result<()>;
    fn clear(&self) -> Result<()>;
    fn items(&self) -> Result<Vec<(Value, Value)>>;
    /// Value codecs for a legacy mathematical call; ordinary items preserve identity.
    fn value_items(&self) -> Result<Vec<(Value, Value)>> {
        self.items()
    }
    fn repr(&self) -> Result<String>;
    /// The runtime's own iterator over `d.keys()`/`values()`/`items()`.
    fn iterator(&self, method: &str) -> Result<Value>;
    /// The runtime object itself, obtained under the runtime lease.
    fn object(&self) -> Result<Value>;
    /// `d.<method>(*args)`: any method, as one whole runtime operation on
    /// the store's own runtime (so a native caller, with no runtime of its
    /// own, can run it).
    fn call(&self, method: &str, _args: Vec<Value>) -> Result<Value> {
        Err(bela_core::Error::Unsupported(format!("dict.{method} on this store")).into())
    }
    /// A `defaultdict`'s `default_factory`.
    fn default_factory(&self) -> Result<Value> {
        Err(bela_core::Error::Unsupported("default_factory on this store".into()).into())
    }
    /// `d.default_factory = factory`.
    fn set_default_factory(&self, _factory: Value) -> Result<()> {
        Err(bela_core::Error::Unsupported("default_factory on this store".into()).into())
    }
}

/// The native store, laid out as CPython's combined dict table so that
/// iteration under mutation behaves as CPython's does (row 24): entries
/// live at stable positions with holes left by deletions, and a resize
/// (when no usable slot remains for a new key) compacts them.
#[derive(Clone)]
pub struct Entries {
    slots: Vec<Option<(i64, Value, Value)>>,
    index: HashMap<i64, Vec<usize>>,
    used: usize,
    usable: usize,
    /// CPython's `DICT_KEYS_UNICODE` table kind: every key an exact `str`
    /// so far (an empty dict starts so). The first other key compacts the
    /// table (`insertion_resize`) before it is inserted.
    unicode: bool,
}
impl Default for Entries {
    fn default() -> Self {
        Entries {
            slots: Vec::new(),
            index: HashMap::new(),
            used: 0,
            usable: 0,
            unicode: true,
        }
    }
}
impl Entries {
    fn find(&self, hash: i64, k: &Value) -> Option<usize> {
        self.index.get(&hash)?.iter().copied().find(|&i| {
            self.slots[i]
                .as_ref()
                .is_some_and(|(_, stored, _)| key::equal(stored, k))
        })
    }
    fn reindex(&mut self) {
        self.index.clear();
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some((h, _, _)) = slot {
                self.index.entry(*h).or_default().push(i);
            }
        }
    }
    /// CPython's `insertion_resize`: a table of the smallest power of two
    /// (at least 8) not below `3 * used`, compacted, with 2/3 of it usable.
    fn resize(&mut self) {
        let size = (self.used * 3).max(8).next_power_of_two();
        self.slots.retain(Option::is_some);
        self.usable = size * 2 / 3 - self.used;
        self.reindex();
    }
    fn push(&mut self, hash: i64, k: Value, v: Value) {
        if self.unicode && !matches!(k, Value::Str(_)) {
            self.unicode = false;
            self.resize();
        } else if self.usable == 0 {
            self.resize();
        }
        self.index.entry(hash).or_default().push(self.slots.len());
        self.slots.push(Some((hash, k, v)));
        self.used += 1;
        self.usable -= 1;
    }
    fn remove(&mut self, i: usize) -> (Value, Value) {
        let (h, k, v) = self.slots[i].take().expect("a live entry");
        if let Some(positions) = self.index.get_mut(&h) {
            positions.retain(|&p| p != i);
        }
        self.used -= 1;
        (k, v)
    }
    /// `dict.popitem()`'s removal of the last entry: CPython lowers the
    /// entry count to it (`dk_nentries = i`), so the next insertion reuses
    /// that position; usable space is not refunded.
    fn pop_tail(&mut self, i: usize) -> (Value, Value) {
        let kv = self.remove(i);
        self.slots.truncate(i);
        kv
    }
    fn value(&self, i: usize) -> Value {
        self.slots[i].as_ref().expect("a live entry").2.clone()
    }
    fn value_mut(&mut self, i: usize) -> &mut Value {
        &mut self.slots[i].as_mut().expect("a live entry").2
    }
    fn live(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|_| i))
    }
    /// Reorder (`OrderedDict.move_to_end`): the entry goes to the end, or
    /// to the front, as a fresh compacted layout.
    fn move_entry(&mut self, i: usize, last: bool) {
        let entry = self.slots[i].take();
        let mut live: Vec<_> = self.slots.drain(..).flatten().collect();
        let entry = entry.expect("a live entry");
        if last {
            live.push(entry);
        } else {
            live.insert(0, entry);
        }
        self.slots = live.into_iter().map(Some).collect();
        self.reindex();
    }
    pub fn items(&self) -> Vec<(Value, Value)> {
        self.slots
            .iter()
            .flatten()
            .map(|(_, k, v)| (k.clone(), v.clone()))
            .collect()
    }
    pub fn len(&self) -> usize {
        self.used
    }
    /// The stored keys with hash `hash`, in table order.
    pub fn candidates(&self, hash: i64) -> Vec<Value> {
        self.index.get(&hash).map_or_else(Vec::new, |slots| {
            slots
                .iter()
                .filter_map(|&i| self.slots[i].as_ref().map(|(_, k, _)| k.clone()))
                .collect()
        })
    }
    /// The table position of key `k`, if present.
    pub fn position_of(&self, k: &Value) -> Option<usize> {
        key::hash(k).ok().and_then(|h| self.find(h, k))
    }
    /// The live entry at or after position `from` (CPython's iterator scan).
    pub fn next_live(&self, from: usize) -> Option<(usize, Value, Value)> {
        (from..self.slots.len()).find_map(|i| {
            self.slots[i]
                .as_ref()
                .map(|(_, k, v)| (i, k.clone(), v.clone()))
        })
    }
}

pub struct Dict {
    pub flavor: Flavor,
    /// A Native `defaultdict`'s `default_factory` (`None` for no factory,
    /// and for the other flavors).
    pub factory: Value,
    pub gate: gate::Gate,
    pub store: Store<Entries, Arc<dyn HostMap>>,
}
pub type State = Shared<Dict>;

pub fn new(flavor: Flavor) -> State {
    Shared::with_protocols(
        flavor.kind(),
        &super::PROTOCOLS,
        Dict {
            flavor,
            factory: Value::None,
            gate: gate::Gate::default(),
            store: Store::Native(Entries::default()),
        },
    )
}

pub fn hosted(flavor: Flavor, host: Arc<dyn HostMap>) -> State {
    Shared::with_protocols(
        flavor.kind(),
        &super::PROTOCOLS,
        Dict {
            flavor,
            factory: Value::None,
            gate: gate::Gate::default(),
            store: Store::Hosted(host),
        },
    )
}

/// `defaultdict(factory)`: empty, with `default_factory` `factory`
/// (`Value::None` for none).
pub fn new_default(factory: Value) -> State {
    let state = new(Flavor::DefaultDict);
    if let Ok(mut guard) = state.lock() {
        guard.factory = factory;
    }
    state
}

/// `d.default_factory` of a `defaultdict`.
pub fn default_factory(state: &State) -> Result<Value> {
    let guard = state.lock().map_err(poisoned)?;
    match &guard.store {
        Store::Native(_) => Ok(guard.factory.clone()),
        Store::Hosted(h) => {
            let h = h.clone();
            drop(guard);
            h.default_factory()
        }
    }
}

/// `d.default_factory = factory` (a mutation: it is published state).
pub fn set_default_factory(state: &State, factory: Value) -> Result<()> {
    let mut guard = state.lock().map_err(poisoned)?;
    let d = &mut *guard;
    match &d.store {
        Store::Native(_) => {
            d.gate.generation = d.gate.generation.wrapping_add(1);
            let old = std::mem::replace(&mut d.factory, factory);
            drop(guard);
            drop(old);
            Ok(())
        }
        Store::Hosted(h) => {
            let h = h.clone();
            drop(guard);
            h.set_default_factory(factory)
        }
    }
}

/// `defaultdict.__missing__(d, k)`: `KeyError(k)` without a factory;
/// otherwise `value = default_factory()`, then `d[k] = value` (both with
/// no lock held), returning that value.
pub fn missing(c: &Ctx<'_>, state: &State, k: &Value) -> Result<Value> {
    let factory = default_factory(state)?;
    if matches!(factory, Value::None) {
        return Err(key_error(k));
    }
    let value = call_factory(c, &factory)?;
    set_item(c, state, k.clone(), value.clone())?;
    Ok(value)
}

/// `factory()`: the builtin classes SymPy passes (`int`, `list`, `set`,
/// `frozenset`, `dict`, `tuple`, ...) natively, anything else through
/// the host's call (a lambda, a bound method, a class).
fn call_factory(c: &Ctx<'_>, factory: &Value) -> Result<Value> {
    if let Value::Builtin(name) = factory {
        match *name {
            "int" => return Ok(Value::int(0)),
            "bool" => return Ok(Value::Bool(false)),
            "float" => return Ok(Value::Float(0.0)),
            "str" => return Ok(Value::str("")),
            "tuple" => return Ok(Value::Tuple(Vec::new())),
            "list" => return Ok(Value::Shared(super::list::new(Vec::new()).object())),
            "dict" => return Ok(Value::Shared(new(Flavor::Dict).object())),
            "set" => {
                return Ok(Value::Shared(
                    super::set::new(c, super::set::Flavor::Set)?.object(),
                ));
            }
            "frozenset" => {
                return Ok(Value::Shared(
                    super::set::new(c, super::set::Flavor::FrozenSet)?.object(),
                ));
            }
            _ => {}
        }
    }
    c.host.call_object(factory, Vec::new())
}

/// The text of a `defaultdict`'s factory in its repr (`<class 'int'>`).
fn factory_repr(c: &Ctx<'_>, factory: &Value) -> Result<String> {
    if let Value::Builtin(
        name @ ("int" | "bool" | "float" | "str" | "tuple" | "list" | "dict" | "set" | "frozenset"),
    ) = factory
    {
        return Ok(format!("<class '{name}'>"));
    }
    super::repr::of(c, factory)
}

pub fn of(value: &Value) -> Option<State> {
    match value {
        Value::Shared(object) => object.typed::<Dict>(),
        _ => None,
    }
}

pub fn flavor(state: &State) -> Result<Flavor> {
    Ok(state.lock().map_err(poisoned)?.flavor)
}

/// The host store, once hosted.
pub fn host(state: &State) -> Result<Option<Arc<dyn HostMap>>> {
    Ok(match &state.lock().map_err(poisoned)?.store {
        Store::Hosted(h) => Some(h.clone()),
        Store::Native(_) => None,
    })
}

/// Where an operation runs: natively (its result) or on the host store.
enum Run<R> {
    Native(R),
    Host(Arc<dyn HostMap>),
}

/// Run `f` on the native entries (`mutates`: bump `generation`), or hand back the host store. A key that
/// is not export-safe makes a runtime export the dict first (A2.4).
fn run<R>(
    c: &Ctx<'_>,
    state: &State,
    operand: Option<&Value>,
    mutates: bool,
    f: impl FnOnce(&mut Entries, &mut gate::Gate) -> R,
) -> Result<Run<R>> {
    if let Some(k) = operand
        && !key::export_safe(k)
        && host(state)?.is_none()
        && c.host.exports_containers()
    {
        super::export::export(c, &Value::Shared(state.object()))?;
    }
    let mut f = Some(f);
    loop {
        let mut guard = state.lock().map_err(poisoned)?;
        let d = &mut *guard;
        match &mut d.store {
            Store::Hosted(h) => return Ok(Run::Host(h.clone())),
            Store::Native(entries) => {
                if mutates {
                    d.gate.generation = d.gate.generation.wrapping_add(1);
                }
                return Ok(Run::Native((f.take().expect("one run"))(
                    entries,
                    &mut d.gate,
                )));
            }
        }
    }
}

pub fn len(c: &Ctx<'_>, state: &State) -> Result<usize> {
    match run(c, state, None, false, |e, _| e.len())? {
        Run::Native(n) => Ok(n),
        Run::Host(h) => h.len(),
    }
}

/// `d[k]`.
pub fn get_item(c: &Ctx<'_>, state: &State, k: &Value) -> Result<Value> {
    let (hash, resolved) = native_operand(c, state, k)?;
    let k = &resolved;
    match run(c, state, Some(k), false, |e, _| {
        hash.and_then(|h| e.find(h, k)).map(|i| e.value(i))
    })? {
        Run::Native(Some(v)) => Ok(v),
        Run::Native(None) if flavor(state)? == Flavor::DefaultDict => missing(c, state, k),
        Run::Native(None) => Err(key_error(k)),
        Run::Host(h) if !c.host.exports_containers() => h.get_native_item(k),
        Run::Host(h) => h.get_item(k),
    }
}

/// The native hash of an operand, None for a hosted dict (the host hashes).
fn native_hash(c: &Ctx<'_>, state: &State, k: &Value) -> Result<Option<i64>> {
    if host(state)?.is_some() || (!key::export_safe(k) && c.host.exports_containers()) {
        return Ok(None);
    }
    key::hash(k).map(Some)
}

/// The operand's native hash and the key a native lookup uses: a content
/// key (contract A2.4) resolved to the equal stored key, compared by its
/// class's `__eq__` with no lock held; any other operand unchanged.
fn native_operand(c: &Ctx<'_>, state: &State, k: &Value) -> Result<(Option<i64>, Value)> {
    resolve_operand(c, state, k, native_hash(c, state, k)?)
}

fn resolve_operand(
    c: &Ctx<'_>,
    state: &State,
    k: &Value,
    hash: Option<i64>,
) -> Result<(Option<i64>, Value)> {
    let Some(h) = hash.filter(|_| key::is_content_key(k)) else {
        return Ok((hash, k.clone()));
    };
    let candidates = match &state.lock().map_err(poisoned)?.store {
        Store::Native(e) => e.candidates(h),
        Store::Hosted(_) => return Ok((hash, k.clone())),
    };
    let found = key::resolve(c, k, candidates)?;
    Ok((hash, found.unwrap_or_else(|| k.clone())))
}

pub fn contains(c: &Ctx<'_>, state: &State, k: &Value) -> Result<bool> {
    // Only the hashing error gets dictionary membership context, not an
    // error raised by an equality comparison or by the hosted dictionary.
    let hash = native_hash(c, state, k).map_err(|error| c.host.dictionary_key_error(k, error))?;
    let (hash, resolved) = resolve_operand(c, state, k, hash)?;
    let k = &resolved;
    match run(c, state, Some(k), false, |e, _| {
        hash.and_then(|h| e.find(h, k)).is_some()
    })? {
        Run::Native(found) => Ok(found),
        Run::Host(h) => h.contains(k),
    }
}

/// A builtin lookup with an out-of-band missing result. Unlike a Value
/// sentinel this survives promotion/export without materializing an identity.
pub fn get_optional(c: &Ctx<'_>, state: &State, k: &Value) -> Result<Option<Value>> {
    let (hash, resolved) = native_operand(c, state, k)?;
    let k = &resolved;
    match run(c, state, Some(k), false, |e, _| {
        hash.and_then(|h| e.find(h, k)).map(|i| e.value(i))
    })? {
        Run::Native(found) => Ok(found),
        Run::Host(h) => h.get_optional(k),
    }
}

#[cfg(test)]
#[path = "dict/optional_lookup_tests.rs"]
mod optional_lookup_tests;

/// `d.get(k, default)`.
pub fn get(c: &Ctx<'_>, state: &State, k: &Value, default: Value) -> Result<Value> {
    let (hash, resolved) = native_operand(c, state, k)?;
    let k = &resolved;
    match run(c, state, Some(k), false, |e, _| {
        hash.and_then(|h| e.find(h, k)).map(|i| e.value(i))
    })? {
        Run::Native(found) => Ok(found.unwrap_or(default)),
        Run::Host(h) => h.get(k, default),
    }
}

/// `d[k] = v`: a new key goes last; a replacement keeps the original key.
pub fn set_item(c: &Ctx<'_>, state: &State, k: Value, v: Value) -> Result<()> {
    let (hash, k) = native_operand(c, state, &k)?;
    let mut pending = Some((k.clone(), v));
    let displaced = match run(c, state, Some(&k), true, |e, g| {
        let (k, v) = pending.take().expect("one write");
        let hash = hash.expect("native hash");
        match e.find(hash, &k) {
            Some(i) => Some(std::mem::replace(e.value_mut(i), v)),
            None => {
                e.push(hash, k, v);
                g.shape = g.shape.wrapping_add(1);
                None
            }
        }
    })? {
        Run::Native(old) => old,
        Run::Host(h) => {
            let (k, v) = pending.take().expect("one write");
            return h.set_item(k, v);
        }
    };
    // A replaced value's finalizer runs with no lock held.
    drop(displaced);
    Ok(())
}

/// `del d[k]`.
pub fn del_item(c: &Ctx<'_>, state: &State, k: &Value) -> Result<()> {
    let (hash, resolved) = native_operand(c, state, k)?;
    let k = &resolved;
    match run(c, state, Some(k), true, |e, g| {
        let i = hash.and_then(|h| e.find(h, k))?;
        g.shape = g.shape.wrapping_add(1);
        Some(e.remove(i))
    })? {
        Run::Native(Some(removed)) => {
            drop(removed);
            Ok(())
        }
        Run::Native(None) => Err(key_error(k)),
        Run::Host(h) => h.del_item(k),
    }
}

/// `d.pop(k[, default])`.
pub fn pop(c: &Ctx<'_>, state: &State, k: &Value, default: Option<Value>) -> Result<Value> {
    let (hash, resolved) = native_operand(c, state, k)?;
    let k = &resolved;
    match run(c, state, Some(k), true, |e, g| {
        let i = hash.and_then(|h| e.find(h, k))?;
        g.shape = g.shape.wrapping_add(1);
        Some(e.remove(i).1)
    })? {
        Run::Native(Some(v)) => Ok(v),
        Run::Native(None) => default.ok_or_else(|| key_error(k)),
        Run::Host(h) => h.pop(k, default),
    }
}

/// `popitem()` (a plain dict pops the last item; `OrderedDict` takes `last`).
pub fn popitem(c: &Ctx<'_>, state: &State, last: bool) -> Result<(Value, Value)> {
    let ordered = flavor(state)? == Flavor::OrderedDict;
    match run(c, state, None, true, |e, g| {
        let i = if last || !ordered {
            e.live().next_back()?
        } else {
            e.live().next()?
        };
        g.shape = g.shape.wrapping_add(1);
        Some(if ordered { e.remove(i) } else { e.pop_tail(i) })
    })? {
        Run::Native(Some(kv)) => Ok(kv),
        Run::Native(None) => {
            let message = if ordered {
                "dictionary is empty"
            } else {
                "popitem(): dictionary is empty"
            };
            Err(key_error(&Value::str(message)))
        }
        Run::Host(h) => h.popitem(last),
    }
}

/// `OrderedDict.move_to_end(k, last)`.
pub fn move_to_end(c: &Ctx<'_>, state: &State, k: &Value, last: bool) -> Result<()> {
    let (hash, resolved) = native_operand(c, state, k)?;
    let k = &resolved;
    match run(c, state, Some(k), true, |e, g| {
        let i = hash.and_then(|h| e.find(h, k))?;
        // A move that changes nothing is not a mutation (CPython's
        // `OrderedDict` iterator keeps going).
        let at_end = if last {
            e.live().next_back() == Some(i)
        } else {
            e.live().next() == Some(i)
        };
        if at_end {
            return Some(());
        }
        e.move_entry(i, last);
        g.shape = g.shape.wrapping_add(1);
        Some(())
    })? {
        Run::Native(Some(())) => Ok(()),
        Run::Native(None) => Err(key_error(k)),
        Run::Host(h) => h.move_to_end(k, last),
    }
}

pub fn clear(c: &Ctx<'_>, state: &State) -> Result<()> {
    match run(c, state, None, true, |e, g| {
        g.shape = g.shape.wrapping_add(1);
        std::mem::take(e)
    })? {
        Run::Native(old) => {
            drop(old);
            Ok(())
        }
        Run::Host(h) => h.clear(),
    }
}

/// The items in iteration order.
pub fn items(c: &Ctx<'_>, state: &State) -> Result<Vec<(Value, Value)>> {
    match run(c, state, None, false, |e, _| e.items())? {
        Run::Native(items) => Ok(items),
        Run::Host(h) => h.items(),
    }
}

/// Read one live pair in iteration order without cloning the other entries.
pub fn item_at(c: &Ctx<'_>, state: &State, index: usize) -> Result<Option<(Value, Value)>> {
    match run(c, state, None, false, |e, _| {
        let slot = if e.used == e.slots.len() {
            e.slots.get(index).and_then(Option::as_ref)
        } else {
            e.slots.iter().flatten().nth(index)
        };
        slot.map(|(_, k, v)| (k.clone(), v.clone()))
    })? {
        Run::Native(pair) => Ok(pair),
        Run::Host(h) => Ok(h.items()?.into_iter().nth(index)),
    }
}

/// Python's `repr`, with the recursion guard (`{...}`).
pub fn repr(c: &Ctx<'_>, state: &State) -> Result<String> {
    if let Some(h) = host(state)? {
        return h.repr();
    }
    super::repr::guarded(state.object().identity(), "{...}", || {
        let flavor = flavor(state)?;
        let entries = items(c, state)?;
        let mut body = Vec::with_capacity(entries.len());
        for (k, v) in &entries {
            body.push(format!(
                "{}: {}",
                super::repr::of(c, k)?,
                super::repr::of(c, v)?
            ));
        }
        let body = format!("{{{}}}", body.join(", "));
        Ok(match flavor {
            Flavor::Dict => body,
            Flavor::OrderedDict if entries.is_empty() => "OrderedDict()".into(),
            Flavor::OrderedDict => format!("OrderedDict({body})"),
            Flavor::DefaultDict => {
                let factory = default_factory(state)?;
                format!("defaultdict({}, {body})", factory_repr(c, &factory)?)
            }
        })
    })
}

/// Contents equality: `OrderedDict == OrderedDict` also compares order.
pub fn equal(c: &Ctx<'_>, a: &State, b: &State) -> Result<bool> {
    if a.object().is(&b.object()) {
        return Ok(true);
    }
    let (left, right) = (items(c, a)?, items(c, b)?);
    if left.len() != right.len() {
        return Ok(false);
    }
    let ordered = flavor(a)? == Flavor::OrderedDict && flavor(b)? == Flavor::OrderedDict;
    for (i, (k, v)) in left.iter().enumerate() {
        let other = if ordered {
            let (k2, v2) = &right[i];
            if !super::compare::equal(c, k, k2)? {
                return Ok(false);
            }
            v2.clone()
        } else {
            if !contains(c, b, k)? {
                return Ok(false);
            }
            get_item(c, b, k)?
        };
        if !super::compare::equal(c, v, &other)? {
            return Ok(false);
        }
    }
    Ok(true)
}
