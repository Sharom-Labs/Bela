//! Engine-owned mutable objects. Identity belongs to the allocation, never
//! to a runtime wrapper. Typed state is protected by one mutex; callers must
//! release its guard before invoking a Host/user callback.
use std::{
    any::Any,
    marker::PhantomData,
    sync::{Arc, Mutex, MutexGuard, Weak},
};

struct Object {
    kind: &'static str,
    /// None: adapters use their legacy per-type code (contract A1).
    protocols: Option<&'static crate::protocols::Protocols>,
    state: Box<dyn Any + Send + Sync>,
}
#[derive(Clone)]
pub struct SharedObject(Arc<Object>);
/// Non-owning runtime view and parent-registry metadata; never pins engine state.
#[derive(Clone)]
pub struct WeakObject(Weak<Object>);
impl WeakObject {
    pub fn is_alive(&self) -> bool {
        self.0.strong_count() != 0
    }
    pub fn upgrade(&self) -> Option<SharedObject> {
        self.0.upgrade().map(SharedObject)
    }
}
impl SharedObject {
    pub fn downgrade(&self) -> WeakObject {
        WeakObject(Arc::downgrade(&self.0))
    }
    pub fn kind(&self) -> &'static str {
        self.0.kind
    }
    /// Facts are attached at construction, including registered owner metadata.
    /// Scheduling and tracing never perform a storage classification lookup.
    pub fn owner_facts(&self) -> Option<&'static crate::payload::SharedFacts> {
        self.0.protocols.and_then(|protocols| protocols.full)
    }
    /// The object's protocol table: its own (`Shared::with_protocols`), or
    /// its payload type's (`crate::payloads`), if either exists.
    pub fn protocols(&self) -> Option<&'static crate::protocols::Protocols> {
        self.0
            .protocols
            .or_else(|| crate::payloads::by_type(&*self.0.state))
    }
    pub fn identity(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    /// Strong owners of the object (a runtime collector reports an edge
    /// only when it is the sole owner).
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.0)
    }
    pub fn typed<T: Send + 'static>(&self) -> Option<Shared<T>> {
        self.0.state.is::<Mutex<T>>().then(|| Shared {
            object: self.clone(),
            marker: PhantomData,
        })
    }
}
impl std::fmt::Debug for SharedObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedObject")
            .field("kind", &self.kind())
            .finish_non_exhaustive()
    }
}
/// Typed ownership of the same object, not a snapshot or copy of its state.
pub struct Shared<T> {
    object: SharedObject,
    marker: PhantomData<fn() -> T>,
}
impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self {
            object: self.object.clone(),
            marker: PhantomData,
        }
    }
}
impl<T: Send + 'static> Shared<T> {
    /// A payload without an explicit table; registered owners may contribute one.
    pub fn new(kind: &'static str, state: T) -> Self {
        Self::make(kind, None, state)
    }
    /// A payload answering for the protocols in `protocols` (contract A1).
    pub fn with_protocols(
        kind: &'static str,
        protocols: &'static crate::protocols::Protocols,
        state: T,
    ) -> Self {
        Self::make(kind, Some(protocols), state)
    }
    fn make(
        kind: &'static str,
        protocols: Option<&'static crate::protocols::Protocols>,
        state: T,
    ) -> Self {
        let state = Box::new(Mutex::new(state));
        let protocols = protocols.or_else(|| crate::registry::shared_protocols(&*state));
        Self {
            object: SharedObject(Arc::new(Object {
                kind,
                protocols,
                state,
            })),
            marker: PhantomData,
        }
    }
    pub fn object(&self) -> SharedObject {
        self.object.clone()
    }
    /// Whether this runtime wrapper is the only owner (for tracing runtime
    /// provenance). External native aliases must keep their runtime roots live.
    pub fn uniquely_owned(&self) -> bool {
        Arc::strong_count(&self.object.0) == 1
    }
    /// Poisoning is reported rather than silently accepting an invariant
    /// potentially broken by a panicking Rust client.
    /// The state if no one holds it (a runtime collector never blocks).
    pub fn try_lock(&self) -> Option<MutexGuard<'_, T>> {
        self.object
            .0
            .state
            .downcast_ref::<Mutex<T>>()
            .expect("typed shared state")
            .try_lock()
            .ok()
    }
    pub fn lock(&self) -> std::sync::LockResult<MutexGuard<'_, T>> {
        self.object
            .0
            .state
            .downcast_ref::<Mutex<T>>()
            .expect("typed shared state")
            .lock()
    }
}
impl<T> std::fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.object.fmt(f)
    }
}

#[cfg(test)]
#[path = "shared/tests.rs"]
mod tests;
