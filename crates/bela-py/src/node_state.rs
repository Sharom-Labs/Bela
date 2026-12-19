//! The Python state of nodes of user classes: the attribute dict of the
//! node's object (classes with a `__dict__`), or the state dict of
//! `_opaque_state`, kept while the node is alive.
//!
//! In SymPy, attributes live on the object, and a container holding the
//! object (`x + m`, `Tuple(m)`) keeps them: its `args` hold the object.
//! Each construction makes a new object with attributes of its own, so
//! several objects of a node may live. Here a container holds the node,
//! not the object: the node's object is the one last constructed or given
//! as an argument (`opaque::crossed`), a container's object keeps the
//! objects of its arguments then (`wrappers::keep_args`), and the dict of
//! the node's object is kept here, keyed by node, for an object of the
//! node made later (once that one is gone), which shares it.
//!
//! The garbage collector can't see the edge from a node to its state, so
//! a cycle through the state (an attribute naming an expression that holds
//! the node) would never be collected if this table's reference were
//! hidden. Instead, the reference is reported (in `traverse`) by the
//! wrapper whose dictionary is kept when only wrappers hold the node
//! (reference counts tell), or by the sole holder of an expression whose
//! nodes, walked from its root, hold every other handle on the node. Equal
//! nodes can have distinct wrapper dictionaries: a reachable peer must not
//! report and thereby root another wrapper's unreachable state cycle. When no such object exists
//! (the node is also held elsewhere, by a memo say), the reference stays
//! unreported and the state lives as long as the node: kept, never
//! cleared while the node lives. One object at most reports a state in a
//! collection (`Entry::claim`), so the collector's counts stay right even
//! if reference counts change on another thread meanwhile.
//!
//! A kept attribute dict is the objects' own dict, never one materialized
//! from an object's inline values: CPython 3.13 and 3.14.0's collector
//! clears the values of such a dict when it collects the object (see
//! `tests/fixtures/cpython_gc_inline_dict_repro.py`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};

use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3::{PyTraverseError, PyVisit};
use bela_core::{Expr, Node, WeakExpr};

use super::PyExpr;

/// The state of a live node.
struct Entry {
    /// Keeps the address from being reused while the entry exists.
    node: WeakExpr,
    /// The node's attribute (or state) dict.
    dict: Py<PyAny>,
    /// The objects of the node counted as holding it (see `attach`).
    wrappers: usize,
    /// The wrapper whose dictionary is kept. Equal nodes can have distinct
    /// live wrappers/dicts; another reachable wrapper must not root this one.
    owner: usize,
    /// The collection (`EPOCH`) in which `claimer` reported `dict`.
    epoch: u64,
    /// The object reporting `dict` to the collector in `epoch`.
    claimer: usize,
    /// The `clear_cache` count when `dict` was kept (see `cleared_since`).
    kept_in: u64,
}

impl Entry {
    /// Whether the object `me` reports the dict in the collection `epoch`:
    /// the first object that may (`may`) does, for the whole collection.
    fn claim(&mut self, epoch: u64, me: usize, may: bool) -> bool {
        if self.epoch == epoch {
            return self.claimer == me;
        }
        if may {
            self.epoch = epoch;
            self.claimer = me;
        }
        may
    }
}

static STATES: LazyLock<Mutex<HashMap<usize, Entry>>> = LazyLock::new(Default::default);

/// The number of entries, read without the lock.
static LIVE: AtomicUsize = AtomicUsize::new(0);

/// Bumped when a collection starts (see `_node_state_gc`).
static EPOCH: AtomicU64 = AtomicU64::new(1);

/// The number of `clear_cache()` calls (see `clear_cache`).
static CLEARS: AtomicU64 = AtomicU64::new(0);

fn states() -> std::sync::MutexGuard<'static, HashMap<usize, Entry>> {
    STATES.lock().unwrap_or_else(|p| p.into_inner())
}

/// Whether `e` is an instance of a user class, whose node may have state.
pub(crate) fn stateful(e: &Expr) -> bool {
    match e.node() {
        Node::Opaque(..) => true,
        Node::Symbol(s) => s.subclass().is_some(),
        _ => false,
    }
}

/// The state kept for `e`, if any.
pub(crate) fn get(py: Python<'_>, e: &Expr) -> Option<Py<PyAny>> {
    if LIVE.load(Relaxed) == 0 {
        return None;
    }
    let map = states();
    map.get(&e.id())
        .filter(|i| i.node.is_alive())
        .map(|i| i.dict.clone_ref(py))
}

/// Keep `dict` as the state of `e` while `e` is alive (replacing the one
/// kept before, whose objects keep counting as holders of `e`).
pub(crate) fn keep(e: &Expr, dict: Py<PyAny>) {
    let mut map = states();
    // Entries are dropped after unlocking: freeing a dict can run Python
    // code.
    let mut removed: Vec<Entry> = Vec::new();
    if map.len() >= 64 && map.len().is_power_of_two() {
        purge(&mut map, &mut removed);
    }
    if let Some(old) = map.get_mut(&e.id()) {
        removed.push(Entry {
            node: old.node.clone(),
            dict: std::mem::replace(&mut old.dict, dict),
            wrappers: 0,
            owner: 0,
            epoch: 0,
            claimer: 0,
            kept_in: 0,
        });
        old.kept_in = CLEARS.load(Relaxed);
    } else {
        map.insert(
            e.id(),
            Entry {
                node: e.downgrade(),
                dict,
                wrappers: 0,
                owner: 0,
                epoch: 0,
                claimer: 0,
                kept_in: CLEARS.load(Relaxed),
            },
        );
    }
    LIVE.store(map.len(), Relaxed);
    drop(map);
    drop(removed);
}

fn purge(map: &mut HashMap<usize, Entry>, removed: &mut Vec<Entry>) {
    let dead: Vec<usize> = map
        .iter()
        .filter(|(_, i)| !i.node.is_alive())
        .map(|(k, _)| *k)
        .collect();
    removed.extend(dead.iter().filter_map(|k| map.remove(k)));
}

/// Whether `clear_cache()` ran since the state of `e` was kept: a cached
/// constructor (`Symbol.__new__` of a subclass) then makes a new object,
/// as SymPy's emptied cache does, instead of handing out the live one.
pub(crate) fn cleared_since(e: &Expr) -> bool {
    let clears = CLEARS.load(Relaxed);
    if clears == 0 || LIVE.load(Relaxed) == 0 {
        return false;
    }
    states().get(&e.id()).is_some_and(|en| en.kept_in < clears)
}

/// The objects SymPy's cache would hold: those `Symbol.__new__` returned
/// for a subclass whose objects have a `__dict__`, the latest last. SymPy's
/// cache keeps up to `SYMPY_CACHE_SIZE` (1000) results, so an attribute
/// set on a temporary symbol is there when the constructor is called again,
/// until `clear_cache()`.
static HELD: Mutex<std::collections::VecDeque<Py<PyAny>>> =
    Mutex::new(std::collections::VecDeque::new());

const HELD_SIZE: usize = 1000;

/// Hold `obj`, the result of a cached constructor (see `HELD`).
pub(crate) fn hold(obj: &Bound<'_, PyAny>) {
    let mut held = HELD.lock().unwrap_or_else(|p| p.into_inner());
    if held
        .back()
        .is_some_and(|last| last.as_ptr() == obj.as_ptr())
    {
        return;
    }
    held.push_back(obj.clone().unbind());
    // Dropped after unlocking: freeing an object can run Python code.
    let evicted = (held.len() > HELD_SIZE).then(|| held.pop_front());
    drop(held);
    drop(evicted);
}

/// The number of `clear_cache()` calls so far (wrapping).
pub(crate) fn clears() -> u32 {
    CLEARS.load(Relaxed) as u32
}

/// `clear_cache()`: the objects of the cached constructors made so far
/// are no longer handed out by them (see `cleared_since`) nor held.
pub(crate) fn clear_cache() {
    CLEARS.fetch_add(1, Relaxed);
    crate::native::result_cache::clear();
    let held = std::mem::take(&mut *HELD.lock().unwrap_or_else(|p| p.into_inner()));
    drop(held);
}

/// Drop the held objects without a `clear_cache()` (the objects made so
/// far stay the constructors' objects while alive): for counting the
/// nodes the caller holds (`live_nodes`).
pub(crate) fn release_held() {
    crate::native::result_cache::clear();
    let held = std::mem::take(&mut *HELD.lock().unwrap_or_else(|p| p.into_inner()));
    drop(held);
}

/// Give `obj`, an object of a class with a `__dict__`, a dict of its own
/// with its attributes, and return it. Its `__dict__` may be a view of
/// values stored in the object, which must not be kept apart from it.
pub(crate) fn own_dict<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    let name = pyo3::intern!(py, "__dict__");
    let d = PyDict::new(py);
    let current = obj.getattr(name)?;
    if current.len()? > 0 {
        d.update(current.cast()?)?;
    }
    // Not an assignment in the source: no subclass `__setattr__` (G9).
    generic_set_dict(obj, &d)?;
    Ok(d.into_any())
}

/// Count `obj`, a new object of `e`, as a holder of `e`, if `e` has state.
pub(crate) fn attach(obj: &Bound<'_, PyAny>, e: &Expr) {
    if LIVE.load(Relaxed) == 0 {
        return;
    }
    let Ok(w) = obj.cast::<PyExpr>() else {
        return;
    };
    let w = w.get();
    let counted = w.counted.swap(true, Relaxed);
    let mut map = states();
    match map.get_mut(&e.id()) {
        Some(en) => {
            en.owner = std::ptr::from_ref(w) as usize;
            if !counted {
                en.wrappers += 1;
            }
        }
        None => w.counted.store(false, Relaxed),
    }
}

/// `e`'s object counted by `attach` is being deallocated: once no object
/// or other node holds `e`, its state goes with it.
pub(crate) fn detach(e: &Expr) {
    let mut map = states();
    let mut removed = None;
    if let Some(en) = map.get_mut(&e.id()) {
        en.wrappers = en.wrappers.saturating_sub(1);
        // The object being deallocated holds the last handle.
        if en.wrappers == 0 && e.strong_count() == 1 {
            removed = map.remove(&e.id());
            LIVE.store(map.len(), Relaxed);
        }
    }
    drop(map);
    drop(removed);
}

/// Report to the collector the states that the object `w` holds (see the
/// module documentation): no Python code runs here.
pub(crate) fn traverse(w: &PyExpr, visit: &PyVisit<'_>) -> Result<(), PyTraverseError> {
    if LIVE.load(Relaxed) == 0 {
        return Ok(());
    }
    let Some(e) = w.inner.get() else {
        return Ok(());
    };
    let own = stateful(e);
    if !own && !e.has_opaque() {
        return Ok(());
    }
    // Never blocks: the lock is only held by code that holds the GIL and
    // allocates no Python objects.
    let Ok(mut map) = STATES.try_lock() else {
        return Ok(());
    };
    let epoch = EPOCH.load(Relaxed);
    let me = std::ptr::from_ref(w) as usize;
    // Only the wrapper whose dict is kept reports the extra reference.
    // Equal nodes do not imply shared dictionaries: reporting from a live
    // peer would pin an otherwise unreachable cycle in another wrapper.
    if own
        && let Some(en) = map.get_mut(&e.id())
        && en.claim(epoch, me, me == en.owner && e.strong_count() == en.wrappers)
    {
        visit.call(&en.dict)?;
    }
    if e.strong_count() != 1 || !e.has_opaque() {
        return Ok(());
    }
    // `w` is the node's sole holder. Walk the nodes it alone holds: a node
    // all of whose handles are kept by walked nodes (each counted with
    // multiplicity); a state is reported when its node's other handles are
    // all objects of its own.
    let mut refs: HashMap<usize, usize> = HashMap::new();
    let mut stack: Vec<&Expr> = vec![e];
    let mut stateful_seen: Vec<&Expr> = Vec::new();
    while let Some(p) = stack.pop() {
        // The handles `p` keeps: its arguments and its class's
        // representative.
        for c in p.args().iter().chain(p.class_anchor()) {
            if !c.has_opaque() && !stateful(c) {
                continue;
            }
            let r = refs.entry(c.id()).or_default();
            *r += 1;
            if *r == 1 && stateful(c) {
                stateful_seen.push(c);
            }
            if *r == c.strong_count() && c.has_opaque() {
                stack.push(c);
            }
        }
    }
    for c in stateful_seen {
        let from_walked = refs.get(&c.id()).copied().unwrap_or(0);
        if let Some(en) = map.get_mut(&c.id())
            && en.claim(epoch, me, c.strong_count() == en.wrappers + from_walked)
        {
            visit.call(&en.dict)?;
        }
    }
    Ok(())
}

/// A `gc.callbacks` entry: a new collection starts a new claiming epoch;
/// a full one also drops the states of dead nodes.
#[pyfunction]
fn _node_state_gc(phase: &str, info: &Bound<'_, PyDict>) -> PyResult<()> {
    if phase != "start" {
        return Ok(());
    }
    EPOCH.fetch_add(1, Relaxed);
    let full = info
        .get_item(pyo3::intern!(info.py(), "generation"))?
        .is_some_and(|g| g.extract::<i64>().is_ok_and(|g| g >= 2));
    if full && LIVE.load(Relaxed) > 0 {
        let mut removed = Vec::new();
        let mut map = states();
        purge(&mut map, &mut removed);
        LIVE.store(map.len(), Relaxed);
        drop(map);
        drop(removed);
    }
    Ok(())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let f = wrap_pyfunction!(_node_state_gc, m)?;
    m.add_function(f.clone())?;
    m.py()
        .import("gc")?
        .getattr("callbacks")?
        .call_method1("append", (f,))?;
    Ok(())
}

/// `object.__setattr__(obj, '__dict__', d)` without the type's own
/// `__setattr__` (`PyObject_GenericSetAttr`): no user code runs.
pub(crate) fn generic_set_dict(obj: &Bound<'_, PyAny>, d: &Bound<'_, PyAny>) -> PyResult<()> {
    let py = obj.py();
    let name = pyo3::intern!(py, "__dict__");
    // SAFETY: attached; all three are live objects; -1 sets an exception.
    let status =
        unsafe { pyo3::ffi::PyObject_GenericSetAttr(obj.as_ptr(), name.as_ptr(), d.as_ptr()) };
    if status < 0 {
        return Err(PyErr::fetch(py));
    }
    Ok(())
}
