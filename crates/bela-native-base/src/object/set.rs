//! Engine-owned `set` and `frozenset` (contracts A2.1–A2.6 extended to sets).
//!
//! A set's iteration order is its hash table's, so it depends on the whole
//! history of the set and on Python's hashes. Two consequences:
//!
//! - **With a runtime, sets are the runtime's own from birth.** [`new`] and
//!   [`from_iterable`] create a Hosted set (Python's `set()` /
//!   `set(iterable)`), so every later operation is CPython's, and no export
//!   ever has to rebuild a table whose layout Python cannot reproduce.
//! - **Natively (no runtime)** the store is CPython 3.14's table replayed
//!   operation for operation (its owner-supplied CPython table) over
//!   CPython's hashes (`key::hash`: Python's numeric, tuple and `None`
//!   hashes, strings and bytes under `PYTHONHASHSEED=0`), so a C caller's set
//!   iterates as CPython with `PYTHONHASHSEED=0` would. Each operation follows
//!   `Objects/setobject.c` (`set_intersection` iterates the smaller set,
//!   `set_difference` copies when the other operand is small, `pop` scans from
//!   its finger, iterators raise `Set changed size during iteration`).
//!
//! A Native set exported to a runtime (a C-made set reaching Python) is
//! rebuilt by adding its items in native order: its contents and future
//! behaviour are Python's; only its first iteration order may differ.
use std::sync::Arc;

pub use super::set_table::Table;

use crate::shared::Shared;
use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::{Store, gate, key, key_error, poisoned};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavor {
    Set,
    FrozenSet,
}
impl Flavor {
    pub const fn kind(self) -> &'static str {
        match self {
            Flavor::Set => "set",
            Flavor::FrozenSet => "frozenset",
        }
    }
}

/// A runtime's builtin set, once it is the authoritative store: each method
/// is one whole runtime operation with the runtime's own exceptions.
pub trait HostSet: Send + Sync + std::fmt::Debug {
    fn len(&self) -> Result<usize>;
    fn contains(&self, v: &Value) -> Result<bool>;
    fn items(&self) -> Result<Vec<Value>>;
    fn repr(&self) -> Result<String>;
    fn iterator(&self) -> Result<Value>;
    /// `s.<method>(*args)` for any set method or operator dunder.
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value>;
    /// The runtime object itself, obtained under the runtime lease.
    fn object(&self) -> Result<Value>;
}

/// An element with native key equality (`key::equal`).
#[derive(Clone)]
pub struct Key(pub Value);
impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        key::equal(&self.0, &other.0)
    }
}

pub struct Set {
    pub flavor: Flavor,
    pub gate: gate::Gate,
    pub store: Store<Table, Arc<dyn HostSet>>,
}
pub type State = Shared<Set>;

fn wrap(flavor: Flavor, store: Store<Table, Arc<dyn HostSet>>) -> State {
    Shared::with_protocols(
        flavor.kind(),
        &super::PROTOCOLS,
        Set {
            flavor,
            gate: gate::Gate::default(),
            store,
        },
    )
}

/// A Native set (natively; see [`new`] for the runtime rule).
pub fn native(flavor: Flavor, table: Table) -> State {
    let frozen = (flavor == Flavor::FrozenSet).then(|| Arc::new(table.clone()));
    let state = wrap(flavor, Store::Native(table));
    if let Some(contents) = frozen {
        let object = state.object();
        let mut displaced = Vec::new();
        {
            let mut registry = frozen_registry().lock().unwrap_or_else(|e| e.into_inner());
            if registry.len() % 256 == 255 {
                let dead: Vec<usize> = registry
                    .iter()
                    .filter(|(_, (w, _))| !w.is_alive())
                    .map(|(k, _)| *k)
                    .collect();
                displaced.extend(dead.into_iter().filter_map(|k| registry.remove(&k)));
            }
            displaced.extend(registry.insert(object.identity(), (object.downgrade(), contents)));
        }
        // Stale contents (which own elements, possibly runtime objects with
        // finalizers) are dropped only after the registry lock is released.
        drop(displaced);
    }
    state
}

type Frozen = std::collections::HashMap<usize, (crate::shared::WeakObject, Arc<Table>)>;

/// The contents of every Native-born frozenset, immutable, by identity: key
/// hashing and equality read them without locking the frozenset (a leaf
/// lock, never held while a node lock is taken), so comparing two distinct
/// equal frozensets inside a container's lock takes no other node lock.
/// Entries stay valid after the frozenset is exported (its contents cannot
/// change).
fn frozen_registry() -> &'static std::sync::Mutex<Frozen> {
    static REGISTRY: std::sync::OnceLock<std::sync::Mutex<Frozen>> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(Default::default)
}

/// The contents of a Native-born frozenset, without locking it.
pub fn frozen(value: &Value) -> Option<Arc<Table>> {
    let Value::Shared(object) = value else {
        return None;
    };
    let registry = frozen_registry().lock().unwrap_or_else(|e| e.into_inner());
    let (weak, contents) = registry.get(&object.identity())?;
    // The address is this object's only while the entry's object lives.
    weak.upgrade()
        .filter(|live| live.is(object))
        .map(|_| contents.clone())
}

pub fn hosted(flavor: Flavor, host: Arc<dyn HostSet>) -> State {
    wrap(flavor, Store::Hosted(host))
}

/// `set()` / `frozenset()`.
pub fn new(c: &Ctx<'_>, flavor: Flavor) -> Result<State> {
    from_items(c, flavor, Vec::new())
}

/// `set(items)` for items in order (`set([a, b])`).
pub fn from_items(c: &Ctx<'_>, flavor: Flavor, items: Vec<Value>) -> Result<State> {
    if c.host.exports_containers() {
        let host = c
            .host
            .container_builder()?
            .set(flavor, Some(Value::Tuple(items)))?;
        return Ok(hosted(flavor, host));
    }
    let mut table = Table::new();
    for item in items {
        add_unlocked(c, &mut table, item)?;
    }
    Ok(native(flavor, table))
}

/// `set(iterable)` / `frozenset(iterable)`: `set_update_internal`, so a set
/// operand is merged (its table copied) rather than added item by item.
pub fn from_iterable(c: &Ctx<'_>, flavor: Flavor, iterable: &Value) -> Result<State> {
    if c.host.exports_containers() {
        let host = c
            .host
            .container_builder()?
            .set(flavor, Some(iterable.clone()))?;
        return Ok(hosted(flavor, host));
    }
    let mut table = Table::new();
    update_table(c, &mut table, iterable)?;
    Ok(native(flavor, table))
}

pub fn of(value: &Value) -> Option<State> {
    match value {
        Value::Shared(object) => object.typed::<Set>(),
        _ => None,
    }
}

pub fn flavor(state: &State) -> Result<Flavor> {
    Ok(state.lock().map_err(poisoned)?.flavor)
}

pub fn host(state: &State) -> Result<Option<Arc<dyn HostSet>>> {
    Ok(match &state.lock().map_err(poisoned)?.store {
        Store::Hosted(h) => Some(h.clone()),
        Store::Native(_) => None,
    })
}

/// CPython 3.14 annotates hash TypeErrors with the outer set operand,
/// including when a tuple's nested element or a user hash raised the error.
/// Plain `hash(value)` and dictionary key hashing keep their own messages.
fn hash(c: &Ctx<'_>, v: &Value) -> Result<u64> {
    key::hash(v).map(|h| h as u64).map_err(|error| {
        if c.host.cpython_minor() >= 14
            && crate::error::exception_class(&error) == Some("TypeError")
        {
            Error::Type(format!(
                "cannot use '{}' as a set element ({})",
                c.host.type_name(v),
                crate::error::error_message(&error),
            ))
            .into()
        } else {
            error
        }
    })
}

/// A copy of the native table (None when Hosted).
pub fn table(state: &State) -> Result<Option<Table>> {
    Ok(match &state.lock().map_err(poisoned)?.store {
        Store::Native(t) => Some(t.clone()),
        Store::Hosted(_) => None,
    })
}

enum Run<R> {
    Native(R),
    Host(Arc<dyn HostSet>),
}

/// Run `f` on the native table (a mutation bumps `generation` and, when it
/// changes the size, `shape`), or hand back the host store. With a runtime,
/// an operand outside the export-safe domain exports the set first (A2.4).
fn run<R>(
    c: &Ctx<'_>,
    state: &State,
    operand: Option<&Value>,
    mutates: bool,
    f: impl FnOnce(&mut Table) -> R,
) -> Result<Run<R>> {
    if let Some(v) = operand
        && !key::export_safe(v)
        && c.host.exports_containers()
        && host(state)?.is_none()
    {
        super::export::export(c, &Value::Shared(state.object()))?;
    }
    let mut guard = state.lock().map_err(poisoned)?;
    let s = &mut *guard;
    match &mut s.store {
        Store::Hosted(h) => Ok(Run::Host(h.clone())),
        Store::Native(t) => {
            let before = t.len();
            let r = f(t);
            if mutates {
                s.gate.generation = s.gate.generation.wrapping_add(1);
                if t.len() != before {
                    s.gate.shape = s.gate.shape.wrapping_add(1);
                }
            }
            Ok(Run::Native(r))
        }
    }
}

/// The operand's native hash, unless the operation will run on the host.
fn operand_hash(c: &Ctx<'_>, state: &State, v: &Value) -> Result<Option<u64>> {
    if host(state)?.is_some() || (!key::export_safe(v) && c.host.exports_containers()) {
        return Ok(None);
    }
    hash(c, v).map(Some)
}

/// The key a native table operation uses for `v`: a content key (contract
/// A2.4) resolved to the equal stored element, compared by its class's
/// `__eq__` with no lock held; any other operand unchanged.
fn resolved(c: &Ctx<'_>, state: &State, h: Option<u64>, v: &Value) -> Result<Value> {
    let Some(h) = h.filter(|_| key::is_content_key(v)) else {
        return Ok(v.clone());
    };
    let candidates = match &state.lock().map_err(poisoned)?.store {
        Store::Native(t) => candidates(t, h),
        Store::Hosted(_) => return Ok(v.clone()),
    };
    Ok(key::resolve(c, v, candidates)?.unwrap_or_else(|| v.clone()))
}

/// The elements of `table` with hash `h`, in table order.
fn candidates(table: &Table, h: u64) -> Vec<Value> {
    table
        .iter_hashed()
        .filter(|(hash, _)| *hash == h)
        .map(|(_, Key(v))| v.clone())
        .collect()
}

/// `table.add(item)` on a table no lock guards (a set being built): a
/// content key equal to an element already present is not added.
fn add_unlocked(c: &Ctx<'_>, table: &mut Table, item: Value) -> Result<()> {
    let h = hash(c, &item)?;
    if key::is_content_key(&item) && key::resolve(c, &item, candidates(table, h))?.is_some() {
        return Ok(());
    }
    table.add(Key(item), h);
    Ok(())
}

fn mutable(state: &State, method: &str) -> Result<()> {
    if flavor(state)? == Flavor::FrozenSet {
        return Err(
            Error::Attribute(format!("'frozenset' object has no attribute '{method}'")).into(),
        );
    }
    Ok(())
}

pub fn len(c: &Ctx<'_>, state: &State) -> Result<usize> {
    match run(c, state, None, false, |t| t.len())? {
        Run::Native(n) => Ok(n),
        Run::Host(h) => h.len(),
    }
}

pub fn contains(c: &Ctx<'_>, state: &State, v: &Value) -> Result<bool> {
    let h = operand_hash(c, state, v)?;
    let probe = Key(resolved(c, state, h, v)?);
    match run(c, state, Some(v), false, |t| {
        t.contains(&probe, h.expect("native hash"))
    })? {
        Run::Native(found) => Ok(found),
        Run::Host(host) => host.contains(v),
    }
}

/// `s.add(v)`.
pub fn add(c: &Ctx<'_>, state: &State, v: Value) -> Result<()> {
    mutable(state, "add")?;
    let h = operand_hash(c, state, &v)?;
    let mut pending = Some(resolved(c, state, h, &v)?);
    match run(c, state, Some(&v), true, |t| {
        t.add(
            Key(pending.take().expect("one add")),
            h.expect("native hash"),
        )
    })? {
        Run::Native(()) => Ok(()),
        Run::Host(host) => host.call("add", vec![v]).map(drop),
    }
}

/// `s.discard(v)`; returns whether `v` was present (natively).
pub fn discard(c: &Ctx<'_>, state: &State, v: &Value) -> Result<bool> {
    mutable(state, "discard")?;
    let h = operand_hash(c, state, v)?;
    let probe = Key(resolved(c, state, h, v)?);
    match run(c, state, Some(v), true, |t| {
        t.discard(&probe, h.expect("native hash"))
    })? {
        Run::Native(found) => Ok(found),
        Run::Host(host) => host.call("discard", vec![v.clone()]).map(|_| true),
    }
}

/// `s.remove(v)`: `KeyError(v)` when absent.
pub fn remove(c: &Ctx<'_>, state: &State, v: &Value) -> Result<()> {
    mutable(state, "remove")?;
    if let Some(h) = host(state)? {
        return h.call("remove", vec![v.clone()]).map(drop);
    }
    if discard(c, state, v)? {
        Ok(())
    } else {
        Err(key_error(v))
    }
}

/// `s.pop()`.
pub fn pop(c: &Ctx<'_>, state: &State) -> Result<Value> {
    mutable(state, "pop")?;
    match run(c, state, None, true, |t| t.pop())? {
        Run::Native(Some(Key(v))) => Ok(v),
        Run::Native(None) => Err(key_error(&Value::str("pop from an empty set"))),
        Run::Host(h) => h.call("pop", vec![]),
    }
}

pub fn clear(c: &Ctx<'_>, state: &State) -> Result<()> {
    mutable(state, "clear")?;
    match run(c, state, None, true, |t| std::mem::take(t))? {
        Run::Native(old) => {
            drop(old);
            Ok(())
        }
        Run::Host(h) => h.call("clear", vec![]).map(drop),
    }
}

/// The items in iteration order.
pub fn items(c: &Ctx<'_>, state: &State) -> Result<Vec<Value>> {
    match run(c, state, None, false, |t| {
        t.iter().map(|k| k.0.clone()).collect()
    })? {
        Run::Native(items) => Ok(items),
        Run::Host(h) => h.items(),
    }
}

/// Read one item in iteration order without cloning the other entries.
pub fn item_at(c: &Ctx<'_>, state: &State, index: usize) -> Result<Option<Value>> {
    match run(c, state, None, false, |t| {
        t.iter().nth(index).map(|k| k.0.clone())
    })? {
        Run::Native(item) => Ok(item),
        Run::Host(h) => Ok(h.items()?.into_iter().nth(index)),
    }
}

/// `set_update_internal(table, other)`: merge a set's table, add a dict's
/// keys or any other iterable's items in order.
fn update_table(c: &Ctx<'_>, table: &mut Table, other: &Value) -> Result<()> {
    if let Some(o) = of(other) {
        if let Some(t) = self::table(&o)? {
            if !t.iter().any(|Key(v)| key::is_content_key(v)) {
                table.merge(&t);
                return Ok(());
            }
        }
    }
    let items = if let Some(d) = super::dict::of(other) {
        super::dict::items(c, &d)?
            .into_iter()
            .map(|(k, _)| k)
            .collect()
    } else {
        iterable_items(c, other)?
    };
    for item in items {
        add_unlocked(c, table, item)?;
    }
    Ok(())
}

/// The items of any native iterable (engine containers, snapshots).
fn iterable_items(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::Tuple(items) | Value::List(items) | Value::Set(items) | Value::FrozenSet(items) => {
            Ok(items.clone())
        }
        _ => {
            if let Some(o) = of(v) {
                return items(c, &o);
            }
            let it = super::iter::of(c, v)?;
            let mut out = Vec::new();
            while let Some(item) = c.host.next_object(&it)? {
                out.push(item);
            }
            Ok(out)
        }
    }
}

/// A native table for an operand: a native set's own, else `set(other)`.
fn operand_table(c: &Ctx<'_>, other: &Value) -> Result<(Table, bool)> {
    if let Some(o) = of(other)
        && let Some(t) = table(&o)?
    {
        return Ok((t, true));
    }
    let mut t = Table::new();
    update_table(c, &mut t, other)?;
    Ok((t, false))
}

/// Whether an operation on `state` must run on a runtime: the set is
/// Hosted, or an operand is a runtime object or a Hosted container.
fn hosted_operation(
    c: &Ctx<'_>,
    state: &State,
    others: &[Value],
) -> Result<Option<Arc<dyn HostSet>>> {
    if let Some(h) = host(state)? {
        return Ok(Some(h));
    }
    if c.host.exports_containers() && others.iter().any(|o| !natively_iterable(o)) {
        super::export::export(c, &Value::Shared(state.object()))?;
        return host(state);
    }
    Ok(None)
}

fn natively_iterable(v: &Value) -> bool {
    let native = |b: Option<bool>| b == Some(false);
    if let Some(o) = of(v) {
        return native(host(&o).ok().map(|h| h.is_some()));
    }
    if let Some(d) = super::dict::of(v) {
        return native(super::dict::host(&d).ok().map(|h| h.is_some()));
    }
    if let Some(l) = super::list::of(v) {
        return native(super::list::host(&l).ok().map(|h| h.is_some()));
    }
    match v {
        Value::Tuple(items) | Value::List(items) => items.iter().all(key::export_safe),
        _ => false,
    }
}

/// One atomic choice: the Native table (a snapshot) or the host store.
fn snapshot(state: &State) -> Result<std::result::Result<Table, Arc<dyn HostSet>>> {
    Ok(match &state.lock().map_err(poisoned)?.store {
        Store::Native(t) => Ok(t.clone()),
        Store::Hosted(h) => Err(h.clone()),
    })
}

fn result(flavor: Flavor, table: Table) -> Value {
    Value::Shared(native(flavor, table).object())
}

/// A set method that builds a new set: `union`, `intersection`,
/// `difference`, `symmetric_difference` (and their operators), natively
/// with CPython's construction order.
pub fn combine(c: &Ctx<'_>, state: &State, method: &str, others: &[Value]) -> Result<Value> {
    if let Some(h) = hosted_operation(c, state, others)? {
        return h.call(method, others.to_vec());
    }
    let flavor = flavor(state)?;
    let mine = match snapshot(state)? {
        Ok(t) => t,
        Err(h) => return h.call(method, others.to_vec()),
    };
    // Snapshots only: content keys compare by their `__eq__` (A2.4).
    let out = key::content_scope(|| combined(c, mine, method, others))?;
    Ok(result(flavor, out))
}

fn combined(c: &Ctx<'_>, mine: Table, method: &str, others: &[Value]) -> Result<Table> {
    Ok(match method {
        "union" => {
            let mut t = mine.copy();
            for o in others {
                update_table(c, &mut t, o)?;
            }
            t
        }
        "intersection" => {
            let mut t = mine.copy();
            for o in others {
                t = intersection(c, &t, o)?;
            }
            t
        }
        "difference" => {
            let mut t = mine.copy();
            for o in others {
                t = difference(c, &t, o)?;
            }
            t
        }
        "symmetric_difference" => {
            let mut t = mine.copy();
            symmetric_update(c, &mut t, &others[0])?;
            t
        }
        _ => unreachable!("combining methods are fixed"),
    })
}

/// `set_intersection`: iterate the smaller of two sets, or the iterable
/// once (decided before the operand is consumed).
fn intersection(c: &Ctx<'_>, mine: &Table, other: &Value) -> Result<Table> {
    let mut out = Table::new();
    if let Some(o) = of(other)
        && let Some(o) = table(&o)?
    {
        let (small, large) = if o.len() > mine.len() {
            (mine, &o)
        } else {
            (&o, mine)
        };
        for (h, k) in small.iter_hashed() {
            if large.contains(k, h) {
                out.add(k.clone(), h);
            }
        }
        return Ok(out);
    }
    // Streamed, stopping once the result is as large as `mine` (CPython).
    for_each_item(c, other, |item| {
        let h = hash(c, &item)?;
        let k = Key(item);
        if mine.contains(&k, h) {
            out.add(k, h);
        }
        Ok(out.len() < mine.len())
    })?;
    Ok(out)
}

/// `set_difference`: a copy minus the operand when the operand is small or
/// not a set or dict; otherwise the entries of `mine` not in the operand.
fn difference(c: &Ctx<'_>, mine: &Table, other: &Value) -> Result<Table> {
    let sized = of(other).is_some() || super::dict::of(other).is_some();
    let (o, _) = operand_table(c, other)?;
    if !sized || (mine.len() >> 2) > o.len() {
        let mut out = mine.copy();
        for (h, k) in o.iter_hashed() {
            out.discard(k, h);
        }
        return Ok(out);
    }
    let mut out = Table::new();
    for (h, k) in mine.iter_hashed() {
        if !o.contains(k, h) {
            out.add(k.clone(), h);
        }
    }
    Ok(out)
}

/// `set_symmetric_difference_update` with the operand as a set.
fn symmetric_update(c: &Ctx<'_>, mine: &mut Table, other: &Value) -> Result<()> {
    let (o, _) = operand_table(c, other)?;
    for (h, k) in o.iter_hashed() {
        if !mine.discard(k, h) {
            mine.add(k.clone(), h);
        }
    }
    Ok(())
}

/// The in-place updates: `update`, `intersection_update`,
/// `difference_update`, `symmetric_difference_update`.
pub fn update(c: &Ctx<'_>, state: &State, method: &str, others: &[Value]) -> Result<()> {
    mutable(state, method)?;
    if let Some(h) = hosted_operation(c, state, others)? {
        return h.call(method, others.to_vec()).map(drop);
    }
    // Each operand is read with no lock held (streamed in source order,
    // stopping at the first error or, for an intersection, as soon as its
    // result is complete), then applied to the live table under its lock:
    // concurrent writes are never overwritten, and the items read before a
    // failure are applied, as CPython keeps them. If the set was published
    // meanwhile, the runtime gets the *read* items (a consumed iterator is
    // never replayed), then the remaining operands.
    for (n, o) in others.iter().enumerate() {
        let (read, failure) = key::content_scope(|| read_operand(c, state, method, o))?;
        let kept = read.clone();
        // Content keys (A2.4) become the equal elements already stored (or
        // read earlier), compared with no lock held.
        let read = if matches!(
            method,
            "update" | "difference_update" | "symmetric_difference_update"
        ) && read.iter().any(|(Key(v), _)| key::is_content_key(v))
        {
            let (mut seen, mut ordered) = (Table::new(), Vec::new());
            for (Key(v), h) in read {
                let v = resolved(c, state, Some(h), &v)?;
                let before = seen.len();
                add_unlocked(c, &mut seen, v.clone())?;
                if seen.len() > before {
                    ordered.push((Key(v), h));
                } else if let Some(first) = key::resolve(c, &v, candidates(&seen, h))? {
                    // Read twice: the first one read stays.
                    ordered.push((Key(first), h));
                }
            }
            ordered
        } else {
            read
        };
        let applied = match method {
            "update" => run_native(state, |t| {
                for (k, h) in read {
                    t.add(k, h);
                }
            })?,
            "intersection_update" => run_native(state, |t| {
                // `read` is the intersection itself (see `read_operand`).
                let mut next = Table::new();
                for (k, h) in read {
                    next.add(k, h);
                }
                drop(std::mem::replace(t, next));
            })?,
            "difference_update" => run_native(state, |t| {
                for (k, h) in &read {
                    t.discard(k, *h);
                }
            })?,
            _ => run_native(state, |t| {
                for (k, h) in read {
                    if !t.discard(&k, h) {
                        t.add(k, h);
                    }
                }
            })?,
        };
        if let Err(h) = applied {
            let items = Value::Tuple(kept.into_iter().map(|(k, _)| k.0).collect());
            h.call(method, vec![items])?;
            if let Some(e) = failure {
                return Err(e);
            }
            return match &others[n + 1..] {
                [] => Ok(()),
                rest => h.call(method, rest.to_vec()).map(drop),
            };
        }
        if let Some(e) = failure {
            return Err(e);
        }
    }
    Ok(())
}

/// One operand of an in-place update, read once with no lock held: its
/// hashed items (for `intersection_update`, the intersection with the
/// current table, stopping when complete) and the error that ended the
/// read, if any (`symmetric_difference_update` reads `set(other)` whole
/// first, so it fails before any change).
#[allow(clippy::type_complexity)]
fn read_operand(
    c: &Ctx<'_>,
    state: &State,
    method: &str,
    o: &Value,
) -> Result<(Vec<(Key, u64)>, Option<crate::NativeError>)> {
    if let Some(other) = of(o)
        && let Some(t) = table(&other)?
    {
        let items: Vec<(Key, u64)> = t.iter_hashed().map(|(h, k)| (k.clone(), h)).collect();
        if method == "intersection_update" {
            let mine = table(state)?.unwrap_or_default();
            let o = Table::from_items(items.into_iter());
            let r = intersect_with(&mine, &o);
            return Ok((r.iter_hashed().map(|(h, k)| (k.clone(), h)).collect(), None));
        }
        return Ok((items, None));
    }
    if method == "symmetric_difference_update" {
        let (t, _) = operand_table(c, o)?;
        return Ok((t.iter_hashed().map(|(h, k)| (k.clone(), h)).collect(), None));
    }
    let mine = if method == "intersection_update" {
        table(state)?.unwrap_or_default()
    } else {
        Table::new()
    };
    let mut read = Vec::new();
    let mut found = Table::new();
    let failure = for_each_item(c, o, |item| {
        let h = hash(c, &item)?;
        let k = Key(item);
        if method == "intersection_update" {
            if mine.contains(&k, h) {
                found.add(k.clone(), h);
                read.push((k, h));
            }
            // CPython stops once the result is as large as the set.
            return Ok(found.len() < mine.len());
        }
        read.push((k, h));
        Ok(true)
    })
    .err();
    Ok((read, failure))
}

/// Draw the items of `v` one at a time, in source order, while `f` returns
/// true; the first error (from the iteration or from `f`) ends it.
fn for_each_item(c: &Ctx<'_>, v: &Value, mut f: impl FnMut(Value) -> Result<bool>) -> Result<()> {
    if let Value::Tuple(items) | Value::List(items) | Value::Set(items) | Value::FrozenSet(items) =
        v
    {
        for item in items {
            if !f(item.clone())? {
                break;
            }
        }
        return Ok(());
    }
    let items = if let Some(d) = super::dict::of(v) {
        // A dict is iterated by its keys.
        Some(
            super::dict::items(c, &d)?
                .into_iter()
                .map(|(k, _)| k)
                .collect::<Vec<_>>(),
        )
    } else if let Some(o) = of(v) {
        Some(items(c, &o)?)
    } else {
        None
    };
    if let Some(items) = items {
        for item in items {
            if !f(item)? {
                break;
            }
        }
        return Ok(());
    }
    let it = super::iter::of(c, v)?;
    while let Some(item) = c.host.next_object(&it)? {
        if !f(item)? {
            break;
        }
    }
    Ok(())
}

/// Run `f` on the live Native table under its lock (a mutation), or hand
/// back the host store if it was published.
fn run_native<R>(
    state: &State,
    f: impl FnOnce(&mut Table) -> R,
) -> Result<std::result::Result<R, Arc<dyn HostSet>>> {
    let mut guard = state.lock().map_err(poisoned)?;
    let s = &mut *guard;
    match &mut s.store {
        Store::Hosted(h) => Ok(Err(h.clone())),
        Store::Native(t) => {
            let before = t.len();
            let r = f(t);
            s.gate.generation = s.gate.generation.wrapping_add(1);
            if t.len() != before {
                s.gate.shape = s.gate.shape.wrapping_add(1);
            }
            Ok(Ok(r))
        }
    }
}

/// `set_intersection(t, other)` for a set operand (the smaller iterated).
fn intersect_with(mine: &Table, o: &Table) -> Table {
    let mut out = Table::new();
    let (small, large) = if o.len() > mine.len() {
        (mine, o)
    } else {
        (o, mine)
    };
    for (h, k) in small.iter_hashed() {
        if large.contains(k, h) {
            out.add(k.clone(), h);
        }
    }
    out
}

/// `issubset`, `issuperset`, `isdisjoint`.
pub fn relation(c: &Ctx<'_>, state: &State, method: &str, other: &Value) -> Result<bool> {
    if let Some(h) = hosted_operation(c, state, std::slice::from_ref(other))? {
        let v = h.call(method, vec![other.clone()])?;
        return c.truthy(&v);
    }
    let mine = match snapshot(state)? {
        Ok(t) => t,
        Err(h) => {
            let v = h.call(method, vec![other.clone()])?;
            return c.truthy(&v);
        }
    };
    key::content_scope(|| relate(c, &mine, method, other))
}

fn relate(c: &Ctx<'_>, mine: &Table, method: &str, other: &Value) -> Result<bool> {
    let (o, _) = operand_table(c, other)?;
    Ok(match method {
        "issubset" => mine.len() <= o.len() && mine.iter_hashed().all(|(h, k)| o.contains(k, h)),
        "issuperset" => o.iter_hashed().all(|(h, k)| mine.contains(k, h)),
        "isdisjoint" => {
            let (small, large) = if o.len() > mine.len() {
                (mine, &o)
            } else {
                (&o, mine)
            };
            !small.iter_hashed().any(|(h, k)| large.contains(k, h))
        }
        _ => unreachable!("relations are fixed"),
    })
}

/// `s.copy()` (a frozenset's copy is itself, as CPython's).
pub fn copy(c: &Ctx<'_>, state: &State) -> Result<Value> {
    if let Some(h) = host(state)? {
        return h.call("copy", vec![]);
    }
    let flavor = flavor(state)?;
    if flavor == Flavor::FrozenSet {
        return Ok(Value::Shared(state.object()));
    }
    let _ = c;
    match snapshot(state)? {
        Ok(t) => Ok(result(flavor, t.copy())),
        Err(h) => h.call("copy", vec![]),
    }
}

/// Set equality (`set == frozenset` compares contents).
pub fn equal(c: &Ctx<'_>, a: &State, b: &State) -> Result<bool> {
    if a.object().is(&b.object()) {
        return Ok(true);
    }
    if let (Some(x), Some(y)) = (table(a)?, table(b)?) {
        return key::content_scope(|| Ok(x.set_eq(&y)));
    }
    let other = Value::Shared(b.object());
    if let Some(h) = host(a)? {
        let v = h.call("__eq__", vec![other])?;
        return c.truthy(&v);
    }
    // Native `a` against a Hosted `b`: compare from `b`'s side.
    equal(c, b, a)
}

/// `hash(frozenset)`; a set is unhashable. A Native-born frozenset keeps
/// its native hash after being exported on its own (its contents are
/// immutable).
pub fn frozen_hash(state: &State) -> Result<i64> {
    if flavor(state)? == Flavor::Set {
        return Err(Error::Type("unhashable type: 'set'".into()).into());
    }
    match frozen(&Value::Shared(state.object())) {
        Some(t) => Ok(t.frozenset_hash() as i64),
        None => {
            Err(Error::Unsupported("the hash of a Python frozenset is its runtime's".into()).into())
        }
    }
}

/// Python's `repr`: `{1, 2}`, `set()`, `frozenset({1})`, `frozenset()`.
pub fn repr(c: &Ctx<'_>, state: &State) -> Result<String> {
    if let Some(h) = host(state)? {
        return h.repr();
    }
    let flavor = flavor(state)?;
    super::repr::guarded(
        state.object().identity(),
        &format!("{}(...)", flavor.kind()),
        || {
            let items = items(c, state)?;
            if items.is_empty() {
                return Ok(format!("{}()", flavor.kind()));
            }
            let mut body = Vec::with_capacity(items.len());
            for item in &items {
                body.push(super::repr::of(c, item)?);
            }
            let body = format!("{{{}}}", body.join(", "));
            Ok(match flavor {
                Flavor::Set => body,
                Flavor::FrozenSet => format!("frozenset({body})"),
            })
        },
    )
}

/// `iter(s)` for a Native set: CPython's `setiter_iternext` (a size change
/// raises `Set changed size during iteration`, then the iterator is
/// exhausted).
pub fn iterator(state: &State) -> Result<Value> {
    // Native versus Hosted is decided, and the live iterator registered, in
    // one lock acquisition: a set with a live native iterator is not
    // published (export checks it at collection and at commit).
    let decided = {
        let mut guard = state.lock().map_err(poisoned)?;
        let s = &mut *guard;
        match &s.store {
            Store::Hosted(h) => Err(h.clone()),
            Store::Native(t) => {
                s.gate.live_iterators += 1;
                Ok(t.len())
            }
        }
    };
    let used = match decided {
        Err(h) => return h.iterator(),
        Ok(used) => used,
    };
    struct Live(State);
    impl Drop for Live {
        fn drop(&mut self) {
            if let Ok(mut guard) = self.0.lock() {
                guard.gate.live_iterators -= 1;
            }
        }
    }
    let mut owner = Some(Live(state.clone()));
    let mut si_used = Some(used);
    let mut position = 0;
    Ok(super::generator::builtin(
        "set_iterator",
        Box::new(move || {
            let Some(live) = owner.as_ref() else {
                return Ok(None);
            };
            let guard = live.0.lock().map_err(poisoned)?;
            let Store::Native(t) = &guard.store else {
                return Err(
                    Error::Runtime("set was exported during native iteration".into()).into(),
                );
            };
            // `setiter_iternext`: a size change raises, and keeps raising (the
            // owner is kept, `si_used = -1`).
            if si_used != Some(t.len()) {
                si_used = None;
                return Err(Error::Runtime("Set changed size during iteration".into()).into());
            }
            let next = t.next_from(position).map(|(i, k)| (i, k.0.clone()));
            drop(guard);
            match next {
                Some((i, k)) => {
                    position = i + 1;
                    Ok(Some(k))
                }
                None => {
                    // Exhausted: the owner is released.
                    owner = None;
                    Ok(None)
                }
            }
        }),
    ))
}
