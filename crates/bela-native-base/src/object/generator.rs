//! Native iterator kinds and generator frames (contract A3.4, gap G7).
//!
//! A [`Value::Iter`] is an opaque step function. Two facts about it are
//! not opaque in CPython, and are kept here, by the cell's address, for
//! the iterators that need them:
//!
//! - **its type**: a generator (`copy`/`pickle` refuse it with `cannot
//!   pickle 'generator' object`), a `list_iterator` (copyable: same list,
//!   same index; a deep copy iterates a deep copy of the list), a builtin
//!   dict/set iterator, or a runtime's own iterator object (exported as
//!   itself). An unregistered `Value::Iter` is a generator: the engine's
//!   lazy sequences are SymPy generator functions.
//! - **a generator's frame**: the values the generator holds between
//!   steps ([`Frame::locals`], CPython's frame locals), which a runtime
//!   collector must see (`gc_edges`/`gc_clear`), so a cycle from an owner
//!   to its own generator (`owner.iterator = iter(owner)`) is collected.
//!
//! Entries are removed when the step function is dropped (before the
//! cell's memory can be reused), and removed entries are dropped after the
//! registry lock is released.
use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use crate::{Ctx, Result, Value};
use bela_core::Error;

use super::{instance, list, poisoned};

/// The shared cell of a [`Value::Iter`].
pub type Cell = Arc<Mutex<crate::NativeIter>>;

/// A native generator's frame: what it holds between steps.
pub struct Frame {
    /// Every engine or runtime value the generator keeps alive between
    /// steps (its receiver, its pending items). A step function keeps only
    /// non-value control state (indices, phases) in its own captures.
    pub locals: Vec<Value>,
    done: bool,
}

/// A `list_iterator`'s position, shared by its step function and its
/// registry entry (for copies and export).
pub struct ListCursor {
    /// None once exhausted (exhaustion releases the list).
    pub owner: Option<list::State>,
    pub index: usize,
}

enum Entry {
    Generator(Weak<Mutex<Frame>>),
    List(Arc<Mutex<ListCursor>>),
    Builtin(&'static str),
    Runtime(Value),
}

/// What an iterator is, as copy, pickle and export see it.
pub enum Kind {
    /// A generator (also any unregistered `Value::Iter`).
    Generator,
    /// A `list_iterator` over `list` (None: exhausted) at `index`.
    List {
        list: Option<list::State>,
        index: usize,
    },
    /// A builtin iterator of a native dict or set (`dict_keyiterator`,
    /// `set_iterator`, ...).
    Builtin(&'static str),
    /// A runtime's own iterator object.
    Runtime(Value),
}

fn registry() -> &'static Mutex<HashMap<usize, Entry>> {
    static REGISTRY: OnceLock<Mutex<HashMap<usize, Entry>>> = OnceLock::new();
    REGISTRY.get_or_init(Default::default)
}

fn key(cell: &Cell) -> usize {
    Arc::as_ptr(cell) as *const () as usize
}

/// Held by a registered step function; dropping the step function
/// unregisters its cell.
pub struct Registration(Arc<AtomicUsize>);
impl Registration {
    /// Mention the registration in a `move` step function so it is
    /// captured (and dropped with it).
    pub fn hold(&self) {}
}
impl Drop for Registration {
    fn drop(&mut self) {
        let key = self.0.load(Ordering::SeqCst);
        if key == 0 {
            return;
        }
        let removed = registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&key);
        drop(removed);
    }
}

fn register(entry: Entry, make: impl FnOnce(Registration) -> Value) -> Value {
    let slot = Arc::new(AtomicUsize::new(0));
    let value = make(Registration(slot.clone()));
    let Value::Iter(cell) = &value else {
        unreachable!("a registered iterator is a Value::Iter");
    };
    let k = key(cell);
    let displaced = registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(k, entry);
    slot.store(k, Ordering::SeqCst);
    drop(displaced);
    value
}

/// The kind of the iterator in `cell`.
pub fn kind(cell: &Cell) -> Kind {
    let registry = registry().lock().unwrap_or_else(|e| e.into_inner());
    match registry.get(&key(cell)) {
        None | Some(Entry::Generator(_)) => Kind::Generator,
        Some(Entry::List(cursor)) => {
            let cursor = cursor.clone();
            drop(registry);
            let guard = cursor.lock().unwrap_or_else(|e| e.into_inner());
            Kind::List {
                list: guard.owner.clone(),
                index: guard.index,
            }
        }
        Some(Entry::Builtin(name)) => Kind::Builtin(name),
        Some(Entry::Runtime(object)) => Kind::Runtime(object.clone()),
    }
}

/// A generator: `step(c, locals)` runs at each `next()` with the frame's
/// locals (the first call is the body up to its first `yield`, as
/// Python's). An error or the end finishes it and releases the frame, as
/// CPython releases a finished generator's frame. Everything the
/// generator keeps alive between steps goes in `locals`, where a runtime
/// collector can see it.
pub fn generator(
    locals: Vec<Value>,
    mut step: impl FnMut(&Ctx<'_>, &mut Vec<Value>) -> Result<Option<Value>> + Send + 'static,
) -> Value {
    let frame = Arc::new(Mutex::new(Frame {
        locals,
        done: false,
    }));
    let weak = Arc::downgrade(&frame);
    register(Entry::Generator(weak), move |registration| {
        Value::iter(move || {
            registration.hold();
            let mut guard = frame.lock().map_err(poisoned)?;
            if guard.done {
                return Ok(None);
            }
            let r = crate::iter_ctx(|c| step(c, &mut guard.locals));
            if !matches!(r, Ok(Some(_))) {
                guard.done = true;
                let released = std::mem::take(&mut guard.locals);
                drop(guard);
                drop(released);
            }
            r
        })
    })
}

/// A `list_iterator` over `l` from `index`: by index, continuing to a grown
/// end; exhaustion is sticky and releases the list. After the list is
/// exported it continues on the runtime's list at the same index.
pub fn list_iterator(l: Option<list::State>, index: usize) -> Value {
    use super::Store;
    let cursor = Arc::new(Mutex::new(ListCursor { owner: l, index }));
    let shared = cursor.clone();
    register(Entry::List(shared), move |registration| {
        Value::iter(move || {
            registration.hold();
            let (l, index) = {
                let guard = cursor.lock().map_err(poisoned)?;
                match &guard.owner {
                    None => return Ok(None),
                    Some(l) => (l.clone(), guard.index),
                }
            };
            let host = {
                let guard = l.lock().map_err(poisoned)?;
                match &guard.store {
                    Store::Native(items) => Err(items.get(index).cloned()),
                    Store::Hosted(h) => Ok(h.clone()),
                }
            };
            let item = match host {
                Err(item) => item,
                Ok(h) => {
                    if (index as u64) < h.len()? as u64 {
                        Some(h.get_item(index as i64)?)
                    } else {
                        None
                    }
                }
            };
            let mut guard = cursor.lock().map_err(poisoned)?;
            match item {
                Some(item) => {
                    guard.index = index + 1;
                    Ok(Some(item))
                }
                None => {
                    let released = guard.owner.take();
                    drop(guard);
                    drop(released);
                    Ok(None)
                }
            }
        })
    })
}

/// A builtin iterator of a native container, named as CPython names its
/// type (`dict_keyiterator`, `set_iterator`).
pub fn builtin(name: &'static str, mut next: crate::NativeIter) -> Value {
    register(Entry::Builtin(name), move |registration| {
        Value::iter(move || {
            registration.hold();
            next()
        })
    })
}

/// A runtime's own iterator `object` (a foreign value), drawn by `next` for
/// native callers; it is exported as `object` itself.
pub fn runtime(
    object: Value,
    next: impl FnMut() -> Result<Option<Value>> + Send + 'static,
) -> Value {
    let mut next = next;
    register(Entry::Runtime(object), move |registration| {
        Value::iter(move || {
            registration.hold();
            next()
        })
    })
}

/// `copy.copy` (`memo` None) or `copy.deepcopy` of an iterator, as
/// CPython's `__reduce__` of its type: a generator refuses; a list
/// iterator reconstructs over the same (deep: the copied) list at its
/// index.
pub fn copy(
    c: &Ctx<'_>,
    cell: &Cell,
    memo: Option<&mut crate::payload::CopyMemo>,
) -> Result<Value> {
    match kind(cell) {
        Kind::Generator => Err(Error::Type("cannot pickle 'generator' object".into()).into()),
        Kind::List { list: None, .. } => Ok(list_iterator(None, 0)),
        Kind::List {
            list: Some(l),
            index,
        } => {
            let Some(memo) = memo else {
                return Ok(list_iterator(Some(l), index));
            };
            if let Some(done) = memo.runtime.get(&key(cell)) {
                return Ok(done.clone());
            }
            let copied = super::copy::deep_in(c, &Value::Shared(l.object()), memo)?;
            let copied =
                list::of(&copied).ok_or_else(|| Error::Type("a list copies to a list".into()))?;
            let it = list_iterator(Some(copied), index);
            memo.runtime.insert(key(cell), it.clone());
            Ok(it)
        }
        Kind::Builtin(name) => Err(Error::Unsupported(format!(
            "copying a native '{name}' object natively is not supported yet"
        ))
        .into()),
        Kind::Runtime(_) => {
            Err(Error::Unsupported("copying a runtime object without its runtime".into()).into())
        }
    }
}

/// A runtime collector's visit: called with each runtime object reachable
/// only through the visited engine edges (a runtime adapter downcasts it).
pub type Visit<'a, E> = &'a mut dyn FnMut(&(dyn Any + Send + Sync)) -> std::result::Result<(), E>;

/// The runtime objects a generator's frame owns, for the runtime's
/// collector (`tp_traverse` of the runtime object wrapping `cell`).
///
/// Only edges that are the sole owner along the whole path are reported:
/// the cell (held only by the wrapper), the frame, and each Foreign value
/// or Hosted instance handle. A shared edge is not reported, so the cycle
/// it closes is kept alive (a leak) rather than cleared under a live
/// native owner. Locks are only tried: a running generator reports
/// nothing.
pub fn gc_edges<E>(cell: &Cell, visit: Visit<'_, E>) -> std::result::Result<(), E> {
    let Some(frame) = owned_frame(cell) else {
        return Ok(());
    };
    // The frame is held by the step function and this upgrade only.
    if Arc::strong_count(&frame) != 2 {
        return Ok(());
    }
    let Ok(guard) = frame.try_lock() else {
        return Ok(());
    };
    for value in &guard.locals {
        value_edges(value, visit)?;
    }
    Ok(())
}

/// `tp_clear`: finish the generator and release its frame, breaking the
/// cycle (only under the same ownership conditions as [`gc_edges`]).
pub fn gc_clear(cell: &Cell) {
    let Some(frame) = owned_frame(cell) else {
        return;
    };
    if Arc::strong_count(&frame) != 2 {
        return;
    }
    let released = match frame.try_lock() {
        Ok(mut guard) => {
            guard.done = true;
            std::mem::take(&mut guard.locals)
        }
        Err(_) => return,
    };
    drop(frame);
    for value in &released {
        clear_value_unique(value);
    }
    drop(released);
}

fn owned_frame(cell: &Cell) -> Option<Arc<Mutex<Frame>>> {
    if Arc::strong_count(cell) != 1 {
        return None;
    }
    let registry = registry().try_lock().ok()?;
    match registry.get(&key(cell)) {
        Some(Entry::Generator(weak)) => weak.upgrade(),
        _ => None,
    }
}

/// Clear owner-retained runtime edges only when this carrier is the sole
/// native owner. Owner callbacks use try-lock/uniqueness rules and drop after
/// releasing locks, just as tracing does.
pub fn clear_value_unique(value: &Value) {
    match value {
        Value::List(values)
        | Value::Tuple(values)
        | Value::Set(values)
        | Value::FrozenSet(values) => {
            for value in values {
                clear_value_unique(value);
            }
        }
        Value::Dict(pairs) => {
            for (key, value) in pairs {
                clear_value_unique(key);
                clear_value_unique(value);
            }
        }
        Value::Payload(payload) if payload.strong_count() == 1 => {
            if let Some(clear) = payload.descriptor().spec().clear_unique {
                clear(payload);
            }
        }
        Value::Shared(object) if object.strong_count() == 1 => {
            if let Some(clear) = object.owner_facts().and_then(|p| p.clear_unique) {
                clear(object);
            }
        }
        _ => {}
    }
}

/// The runtime objects `value` owns alone: a Foreign value's object, a
/// Hosted instance's view, the items of snapshot containers.
pub fn value_edges<E>(value: &Value, visit: Visit<'_, E>) -> std::result::Result<(), E> {
    match value {
        Value::Foreign(object) if Arc::strong_count(object) == 1 => visit(&**object),
        Value::Payload(payload) if payload.strong_count() == 1 => {
            let mut error = None;
            (payload.descriptor().spec().trace_unique)(payload, &mut |edge| match value_edges(
                edge, visit,
            ) {
                Ok(()) => true,
                Err(e) => {
                    error = Some(e);
                    false
                }
            });
            error.map_or(Ok(()), Err)
        }
        Value::Tuple(items) | Value::List(items) | Value::Set(items) | Value::FrozenSet(items) => {
            for item in items {
                value_edges(item, visit)?;
            }
            Ok(())
        }
        Value::Dict(pairs) => {
            for (k, v) in pairs {
                value_edges(k, visit)?;
                value_edges(v, visit)?;
            }
            Ok(())
        }
        Value::Shared(object) if object.strong_count() == 1 => {
            if let Some(full) = object.owner_facts() {
                let mut error = None;
                (full.trace_unique)(object, &mut |edge| match value_edges(edge, visit) {
                    Ok(()) => true,
                    Err(e) => {
                        error = Some(e);
                        false
                    }
                });
                if let Some(error) = error {
                    return Err(error);
                }
            }
            instance::gc_view(object, visit)
        }
        _ => Ok(()),
    }
}
