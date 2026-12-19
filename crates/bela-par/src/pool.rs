//! The one pool (design §7.2).

use std::cell::Cell;
use std::sync::{Arc, Condvar, Mutex, RwLock};

use rayon::{ThreadPool, ThreadPoolBuilder};

/// The pool and its size. Regions in flight hold their own `Arc`, so a
/// resize never stops running work: the old pool's threads exit once its
/// last region ends.
static POOL: RwLock<Option<(usize, Arc<ThreadPool>)>> = RwLock::new(None);

/// The number of regions running, for [`wait_idle`] (before a fork).
static ACTIVE: Mutex<usize> = Mutex::new(0);
static IDLE: Condvar = Condvar::new();

/// The stack each worker reserves: the engine allows deep recursion
/// (`recursion::MAX_DEPTH`), and the recursion guard grows the stack on
/// the heap per thread when it runs low.
const STACK: usize = 64 * 1024 * 1024;

thread_local! {
    static IN_WORKER: Cell<bool> = const { Cell::new(false) };
}

/// Whether this thread is one of bela's workers. A region started here
/// runs inline.
#[inline]
pub fn in_worker() -> bool {
    IN_WORKER.with(Cell::get)
}

/// The pool of `n` threads, built (or rebuilt at a new size) on demand.
pub(crate) fn pool(n: usize) -> Option<Arc<ThreadPool>> {
    if let Some((size, p)) = &*POOL.read().unwrap_or_else(|e| e.into_inner())
        && *size == n
    {
        return Some(p.clone());
    }
    let mut slot = POOL.write().unwrap_or_else(|e| e.into_inner());
    if let Some((size, p)) = &*slot
        && *size == n
    {
        return Some(p.clone());
    }
    let built = ThreadPoolBuilder::new()
        .num_threads(n)
        .thread_name(|i| format!("bela-worker-{i}"))
        .stack_size(STACK)
        .start_handler(|_| IN_WORKER.with(|w| w.set(true)))
        .build()
        .ok()?;
    let p = Arc::new(built);
    *slot = Some((n, p.clone()));
    Some(p)
}

/// Counts a running region while it lives.
pub(crate) struct Active;

impl Active {
    pub(crate) fn enter() -> Active {
        *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        Active
    }
}

impl Drop for Active {
    fn drop(&mut self) {
        let mut n = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        *n -= 1;
        if *n == 0 {
            IDLE.notify_all();
        }
    }
}

/// Block until no region is running (`os.register_at_fork(before=...)`):
/// a worker holding an intern shard lock at the fork would leave it locked
/// forever in the child.
pub fn wait_idle() {
    let mut n = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
    while *n > 0 {
        n = IDLE.wait(n).unwrap_or_else(|e| e.into_inner());
    }
}

/// In the child of a fork: the pool's threads don't exist there, so the
/// pool is forgotten (leaked, never joined) and rebuilt lazily, and the
/// process counts as a pool worker (the default size becomes 1).
pub fn after_fork_in_child() {
    let mut slot = POOL.write().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = slot.take() {
        std::mem::forget(p);
    }
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = 0;
    crate::size::mark_worker_process();
}
