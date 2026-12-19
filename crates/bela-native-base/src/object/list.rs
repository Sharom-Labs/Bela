//! Engine-owned `list` (contracts A2.1–A2.6): Native items until exported,
//! then the runtime's own list, reached by whole operations.
use std::sync::Arc;

use crate::shared::Shared;
use crate::{Ctx, Result, Value};

use super::{Store, gate, index_error, normalize, poisoned};

/// A runtime's builtin list, once it is the authoritative store. Each method
/// is one whole runtime operation (`l[i]` with the caller's index, not a
/// length followed by a normalized index), raising the runtime's exceptions.
pub trait HostList: Send + Sync + std::fmt::Debug {
    fn len(&self) -> Result<usize>;
    fn get_item(&self, index: i64) -> Result<Value>;
    fn set_item(&self, index: i64, value: Value) -> Result<()>;
    fn append(&self, value: Value) -> Result<()>;
    fn insert(&self, index: i64, value: Value) -> Result<()>;
    fn pop(&self, index: i64) -> Result<Value>;
    fn remove(&self, value: &Value) -> Result<()>;
    fn clear(&self) -> Result<()>;
    fn items(&self) -> Result<Vec<Value>>;
    /// Value codecs for a legacy mathematical call; ordinary items preserve identity.
    fn value_items(&self) -> Result<Vec<Value>> {
        self.items()
    }
    fn repr(&self) -> Result<String>;
    /// The runtime's own iterator over the list.
    fn iterator(&self) -> Result<Value>;
    /// The runtime object, obtained under the runtime lease.
    fn object(&self) -> Result<Value>;
    /// `l.<method>(*args)` as one whole runtime operation on the store's own
    /// runtime.
    fn call(&self, method: &str, _args: Vec<Value>) -> Result<Value> {
        Err(bela_core::Error::Unsupported(format!("list.{method} on this store")).into())
    }
}

pub struct List {
    pub gate: gate::Gate,
    pub store: Store<Vec<Value>, Arc<dyn HostList>>,
}
pub type State = Shared<List>;

pub const KIND: &str = "list";

pub fn new(items: Vec<Value>) -> State {
    Shared::with_protocols(
        KIND,
        &super::PROTOCOLS,
        List {
            gate: gate::Gate::default(),
            store: Store::Native(items),
        },
    )
}

pub fn hosted(host: Arc<dyn HostList>) -> State {
    Shared::with_protocols(
        KIND,
        &super::PROTOCOLS,
        List {
            gate: gate::Gate::default(),
            store: Store::Hosted(host),
        },
    )
}

pub fn of(value: &Value) -> Option<State> {
    match value {
        Value::Shared(object) => object.typed::<List>(),
        _ => None,
    }
}

pub fn host(state: &State) -> Result<Option<Arc<dyn HostList>>> {
    Ok(match &state.lock().map_err(poisoned)?.store {
        Store::Hosted(h) => Some(h.clone()),
        Store::Native(_) => None,
    })
}

enum Run<R> {
    Native(R),
    Host(Arc<dyn HostList>),
}

/// Run `f` on the native items (a mutation bumps `generation`), or hand back the host store. Reads bump
/// nothing.
fn run<R>(state: &State, mutates: bool, f: impl FnOnce(&mut Vec<Value>) -> R) -> Result<Run<R>> {
    let mut f = Some(f);
    loop {
        let mut guard = state.lock().map_err(poisoned)?;
        let l = &mut *guard;
        match &mut l.store {
            Store::Hosted(h) => return Ok(Run::Host(h.clone())),
            Store::Native(items) => {
                if mutates {
                    l.gate.generation = l.gate.generation.wrapping_add(1);
                }
                return Ok(Run::Native((f.take().expect("one run"))(items)));
            }
        }
    }
}

pub fn len(state: &State) -> Result<usize> {
    match run(state, false, |items| items.len())? {
        Run::Native(n) => Ok(n),
        Run::Host(h) => h.len(),
    }
}

/// `l[index]`.
pub fn get_item(state: &State, index: i64) -> Result<Value> {
    match run(state, false, |items| {
        normalize(index, items.len()).map(|i| items[i].clone())
    })? {
        Run::Native(item) => item.ok_or_else(|| index_error("list index out of range")),
        Run::Host(h) => h.get_item(index),
    }
}

/// `l[index] = value`.
pub fn set_item(state: &State, index: i64, value: Value) -> Result<()> {
    let mut pending = Some(value);
    match run(state, true, |items| {
        normalize(index, items.len())
            .map(|i| std::mem::replace(&mut items[i], pending.take().expect("one write")))
    })? {
        Run::Native(Some(old)) => {
            drop(old);
            Ok(())
        }
        Run::Native(None) => Err(index_error("list assignment index out of range")),
        Run::Host(h) => h.set_item(index, pending.take().expect("one write")),
    }
}

pub fn append(state: &State, value: Value) -> Result<()> {
    let mut pending = Some(value);
    match run(state, true, |items| {
        items.push(pending.take().expect("one write"))
    })? {
        Run::Native(()) => Ok(()),
        Run::Host(h) => h.append(pending.take().expect("one write")),
    }
}

/// `l.insert(index, value)` (Python clamps the index).
pub fn insert(state: &State, index: i64, value: Value) -> Result<()> {
    let mut pending = Some(value);
    match run(state, true, |items| {
        let n = items.len() as i64;
        let i = if index < 0 {
            (index + n).max(0)
        } else {
            index.min(n)
        };
        items.insert(i as usize, pending.take().expect("one write"))
    })? {
        Run::Native(()) => Ok(()),
        Run::Host(h) => h.insert(index, pending.take().expect("one write")),
    }
}

/// `l.pop(index)`.
pub fn pop(state: &State, index: i64) -> Result<Value> {
    match run(state, true, |items| match normalize(index, items.len()) {
        Some(i) => Ok(items.remove(i)),
        None => Err(items.is_empty()),
    })? {
        Run::Native(Ok(item)) => Ok(item),
        Run::Native(Err(empty)) => Err(index_error(if empty {
            "pop from empty list"
        } else {
            "pop index out of range"
        })),
        Run::Host(h) => h.pop(index),
    }
}

/// `l.remove(x)`: compares in order with no lock held; if the list changed
/// during a comparison, continues on the current state, as CPython's
/// `list.remove` re-reads the list at each step.
pub fn remove(c: &Ctx<'_>, state: &State, value: &Value) -> Result<()> {
    if let Some(h) = host(state)? {
        return h.remove(value);
    }
    let mut i = 0;
    loop {
        let candidate = {
            let guard = state.lock().map_err(poisoned)?;
            let Store::Native(items) = &guard.store else {
                drop(guard);
                return remove(c, state, value);
            };
            items.get(i).cloned()
        };
        let Some(candidate) = candidate else {
            return Err(
                bela_core::Error::InvalidArgument("list.remove(x): x not in list".into()).into(),
            );
        };
        if super::compare::equal(c, &candidate, value)? {
            let removed = run(state, true, |items| {
                (i < items.len()).then(|| items.remove(i))
            })?;
            match removed {
                Run::Native(Some(item)) => {
                    drop(item);
                    return Ok(());
                }
                Run::Native(None) => {}
                Run::Host(h) => return h.remove(value),
            }
        }
        i += 1;
    }
}

pub fn clear(state: &State) -> Result<()> {
    match run(state, true, std::mem::take)? {
        Run::Native(old) => {
            drop(old);
            Ok(())
        }
        Run::Host(h) => h.clear(),
    }
}

/// `l.reverse()` in place.
pub fn reverse(state: &State) -> Result<()> {
    match run(state, true, |items| items.reverse())? {
        Run::Native(()) => Ok(()),
        Run::Host(h) => h.call("reverse", Vec::new()).map(drop),
    }
}

/// `list.sort`'s start: the Native items, leaving the list empty, and the
/// generation that marks "not modified since" (contract A6.8).
pub fn take_for_sort(state: &State) -> Result<(Vec<Value>, u64)> {
    let mut guard = state.lock().map_err(poisoned)?;
    let l = &mut *guard;
    l.gate.generation = l.gate.generation.wrapping_add(1);
    let generation = l.gate.generation;
    match &mut l.store {
        Store::Native(items) => Ok((std::mem::take(items), generation)),
        Store::Hosted(_) => {
            Err(bela_core::Error::Unsupported("sort of a Hosted list".into()).into())
        }
    }
}

/// `list.sort`'s end: the sorted items replace whatever a callback put in
/// the list meanwhile; true if it was modified (or published) meanwhile.
pub fn restore_after_sort(state: &State, items: Vec<Value>, generation: u64) -> Result<bool> {
    let displaced;
    let modified;
    {
        let mut guard = state.lock().map_err(poisoned)?;
        let l = &mut *guard;
        modified = l.gate.generation != generation;
        l.gate.generation = l.gate.generation.wrapping_add(1);
        match &mut l.store {
            Store::Native(old) => displaced = std::mem::replace(old, items),
            Store::Hosted(h) => {
                let h = h.clone();
                drop(guard);
                h.clear()?;
                for item in items {
                    h.append(item)?;
                }
                return Ok(true);
            }
        }
    }
    drop(displaced);
    Ok(modified)
}

pub fn items(state: &State) -> Result<Vec<Value>> {
    match run(state, false, |items| items.clone())? {
        Run::Native(items) => Ok(items),
        Run::Host(h) => h.items(),
    }
}

/// Python's `repr`, with the recursion guard (`[...]`).
pub fn repr(c: &Ctx<'_>, state: &State) -> Result<String> {
    if let Some(h) = host(state)? {
        return h.repr();
    }
    super::repr::guarded(state.object().identity(), "[...]", || {
        let items = items(state)?;
        let mut body = Vec::with_capacity(items.len());
        for item in &items {
            body.push(super::repr::of(c, item)?);
        }
        Ok(format!("[{}]", body.join(", ")))
    })
}

pub fn equal(c: &Ctx<'_>, a: &State, b: &State) -> Result<bool> {
    if a.object().is(&b.object()) {
        return Ok(true);
    }
    let (left, right) = (items(a)?, items(b)?);
    if left.len() != right.len() {
        return Ok(false);
    }
    for (x, y) in left.iter().zip(&right) {
        if !super::compare::equal(c, x, y)? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
#[path = "list/literal_tests.rs"]
mod literal_tests;
