//! The Context handle, interner storage and ownership boundary.
//! Implementation modules preserve the same allocation and state scopes.

use std::cell::{Cell, RefCell};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicU64, AtomicUsize};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, Weak};

use hashbrown::HashTable;

use super::{Compound, Expr, Func, HAS_EXTENDED_SYMBOL, HAS_SUBS, HAS_UNITS, Node, Special};
use crate::hash::mix;

/// Options fixed when a context is created.
///
/// Construction always follows SymPy's automatic evaluation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// Flatten nested `Add` and `Mul` during construction (SymPy behaviour).
    /// Turning this off is not SymPy-compatible.
    pub flatten: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { flatten: true }
    }
}

const SHARDS: usize = 64;

/// AssocOp's instance slot is distinct from both structure and logical facts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AssocState {
    Raw,
    Evaluated,
    Commutative(Option<bool>),
}

pub(crate) struct CtxInner {
    shards: Box<[Mutex<HashTable<Weak<NodeInner>>>]>,
    /// Per shard, the number of equality-class representatives keyed
    /// interning has published in it (see `Context::intern_by_key_state`).
    /// Read and written only under that shard's lock, which orders them.
    /// (`intern_with` files no node that keyed interning takes for a
    /// representative, short of a full 64-bit hash collision.)
    keyed_gens: Box<[AtomicU64]>,
    pub(crate) options: Options,
    native_names: Mutex<name_registry::NativeNames>,
}

/// The shard a table hash is filed in. hashbrown uses the low bits for the
/// bucket and the top 7 for its control bytes, so pick it from bits in
/// between.
#[inline]
fn shard_index(hash: u64) -> usize {
    (hash >> 40) as usize % SHARDS
}

impl CtxInner {
    fn shard(&self, hash: u64) -> MutexGuard<'_, HashTable<Weak<NodeInner>>> {
        self.shards[shard_index(hash)]
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }
}

/// An intern table. Expressions from different contexts cannot be mixed;
/// copy one across with [`Context::import`].
///
/// [`Context::global`] is the process-wide default used by the SymPy-compatible
/// Python API. Cloning a `Context` gives another handle to the same table.
#[derive(Clone)]
pub struct Context(pub(crate) Arc<CtxInner>);

static GLOBAL: LazyLock<Context> = LazyLock::new(Context::new);

impl Context {
    pub fn new() -> Context {
        Context::with_options(Options::default())
    }

    pub fn with_options(options: Options) -> Context {
        let shards = (0..SHARDS).map(|_| Mutex::new(HashTable::new())).collect();
        let keyed_gens = (0..SHARDS).map(|_| AtomicU64::new(0)).collect();
        Context(Arc::new(CtxInner {
            shards,
            keyed_gens,
            options,
            native_names: Mutex::default(),
        }))
    }

    /// The process-wide default context.
    pub fn global() -> &'static Context {
        &GLOBAL
    }

    pub fn options(&self) -> &Options {
        &self.0.options
    }

    /// Whether `e` belongs to this context.
    pub fn owns(&self, e: &Expr) -> bool {
        Arc::ptr_eq(&self.0, &e.0.ctx)
    }

    /// `ContextMismatch` unless `e` belongs to this context.
    pub fn check_owned(&self, e: &Expr) -> crate::error::Result<()> {
        if self.owns(e) {
            Ok(())
        } else {
            Err(crate::error::Error::ContextMismatch)
        }
    }

    pub fn ptr_eq(&self, other: &Context) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Number of live interned nodes (approximate while other threads are
    /// creating or dropping nodes).
    pub fn len(&self) -> usize {
        self.0
            .shards
            .iter()
            .map(|s| s.lock().unwrap_or_else(|e| e.into_inner()).len())
            .sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Count live nodes after dropping this thread's construction memos.
    /// Other threads' caches may still retain expressions. This does not
    /// advance the process-wide cache epoch or clear shared numeric caches.
    #[doc(hidden)]
    pub fn len_after_local_memo_clear(&self) -> usize {
        crate::build::clear_thread_memos();
        self.len()
    }

    /// Release this handle as a raw pointer, for FFI.
    #[doc(hidden)]
    pub fn into_raw(self) -> *const std::ffi::c_void {
        Arc::into_raw(self.0).cast()
    }

    /// # Safety
    /// `p` must come from [`Context::into_raw`] and not have been reclaimed.
    #[doc(hidden)]
    pub unsafe fn from_raw(p: *const std::ffi::c_void) -> Context {
        Context(unsafe { Arc::from_raw(p.cast()) })
    }

    /// A raw pointer to this context, without transferring ownership: valid
    /// while this handle lives.
    #[doc(hidden)]
    pub fn as_raw(&self) -> *const std::ffi::c_void {
        Arc::as_ptr(&self.0).cast()
    }

    /// Borrow a raw pointer as a new handle.
    ///
    /// # Safety
    /// `p` must come from [`Context::into_raw`] and still be live.
    #[doc(hidden)]
    pub unsafe fn clone_from_raw(p: *const std::ffi::c_void) -> Context {
        let p = p.cast::<CtxInner>();
        unsafe {
            Arc::increment_strong_count(p);
            Context(Arc::from_raw(p))
        }
    }
}

impl Default for Context {
    fn default() -> Self {
        Context::new()
    }
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Context({:p})", Arc::as_ptr(&self.0))
    }
}

/// The number of live nodes that are not the representative of their
/// equality class, in all contexts.
static VARIANTS: AtomicUsize = AtomicUsize::new(0);

/// Whether some live node is not its class's representative. While none
/// is, equal nodes are identical, so equality is identity.
///
/// A thread holding such a node got it after the increment made before
/// the node was published, and the count can't fall below the number of
/// such nodes alive, so it reads a nonzero count while it holds one.
#[inline]
pub(crate) fn variants_alive() -> bool {
    VARIANTS.load(Relaxed) != 0
}

mod equality;
mod importing;
mod interning;
mod keyed;
mod lifetime;
pub(super) mod name_registry;
mod node_state;
mod stored;
#[cfg(test)]
mod tests;

use equality::{identical, same_public_value};
pub(crate) use lifetime::drop_at_thread_exit;
pub(crate) use node_state::NodeInner;
