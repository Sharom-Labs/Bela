//! Parallel regions over expressions (`docs/design/parallelism.md`).
//!
//! The pool itself is `bela-par`; this module adds what it takes for an
//! expression operation to run on a worker and give exactly the serial
//! result:
//!
//! - [`ThreadState`](state::ThreadState): the calling thread's settings
//!   (`evaluate`, `distribute` and the other flags, the mpmath working
//!   precision, the polys configuration, ...), captured on the caller and
//!   installed around every task. When a setting can't leave the thread
//!   (a host callback such as a custom `simplify` measure, or a scoped
//!   state that is not at its default), the region runs serially. Every
//!   `thread_local!` in the workspace is classified in
//!   `tests/thread_locals.txt` (guarded by `tests/thread_local_guard.rs`).
//! - Items that need the host ([`Expr::needs_host`]: user classes and user
//!   `Function`s with host methods) keep the region on the calling thread.
//! - The Dummy watermark: a result holding a Dummy created inside the
//!   region would show a scheduling-dependent index, so the region is then
//!   re-run serially from the same Dummy count (when no other thread took a
//!   number meanwhile, see [`DummiesMade`]). A task that leaves an
//!   error in a deferred-error channel (or a pending warning) is re-run
//!   serially the same way.
//! - Worker memos are emptied after every region, without changing
//!   [`crate::build::memo_epoch`].
//!
//! With one thread (the default) [`map_exprs`] is the serial loop: one
//! thread-local and one atomic load decide that.

pub(crate) mod state;

use crate::error::Result;
use crate::expr::Expr;

pub use bela_par::Captured;
pub use bela_par::register as register_runtime_state;
pub use bela_par::{
    default_threads, in_worker, install_release_wait, interrupt, is_worker_process,
    mark_worker_process, regions_run, set_thread_override, set_threads, thread_override, threads,
    wait_idle,
};

/// In the child of a fork: rebuild the pool lazily, and number new dummies
/// apart from those of the parent and its other children.
pub fn after_fork_in_child() {
    bela_par::after_fork_in_child();
    crate::expr::restart_dummy_numbers();
}

/// Register the engine's thread state and worker memo clearing with the
/// pool (once per process).
pub fn register() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        bela_par::register_first("bela-core", state::capture, state::clear_worker_memos);
    });
}

/// `items.iter().map(f).collect()`, on the pool when it may run there and
/// [`threads`] is above 1. Results are in index order and the error of the
/// lowest failing index is returned, so the outcome is the serial loop's.
pub fn map_exprs(items: &[Expr], f: impl Fn(&Expr) -> Result<Expr> + Sync) -> Result<Vec<Expr>> {
    if bela_par::threads() <= 1 || items.len() < 2 || bela_par::in_worker() {
        return items.iter().map(&f).collect();
    }
    if items.iter().any(Expr::needs_host) {
        return items.iter().map(&f).collect();
    }
    register();
    let dummies = crate::expr::dummy_count();
    let wait = |poll: &mut dyn FnMut(std::time::Duration) -> bool, cancel: &dyn Fn()| {
        crate::interrupt::wait(poll, cancel)
    };
    let opts = bela_par::Options {
        min_items: 2,
        wait: Some(&wait),
        interrupted: Some(&interrupted),
    };
    register();
    let made = DummiesMade::default();
    let r = made.count(|| {
        bela_par::map(items, &opts, |_, e| {
            let r = f(e)?;
            // A channel left full would be raised by the serial loop's caller;
            // re-run serially so that it is.
            if state::channels_pending() {
                clear_channels();
                return Ok(None);
            }
            Ok(Some(r))
        })
    })?;
    let watermark = crate::expr::auto_dummy_index(dummies);
    let complete: Option<Vec<Expr>> = r.into_iter().collect();
    match complete {
        Some(out) if !out.iter().any(|e| has_dummy_from(e, watermark)) => Ok(out),
        _ => {
            made.give_back(dummies);
            items.iter().map(&f).collect()
        }
    }
}

thread_local! {
    /// The [`SerialScope`]s open on this thread.
    static SERIAL_SCOPES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// While one is alive, parallel regions started on its thread run serially:
/// for per-thread state of a subsystem that can't reach workers (a trace
/// session's buffer, T0720).
pub struct SerialScope(());

impl SerialScope {
    pub fn enter() -> SerialScope {
        SERIAL_SCOPES.set(SERIAL_SCOPES.get() + 1);
        SerialScope(())
    }
}

impl Drop for SerialScope {
    fn drop(&mut self) {
        SERIAL_SCOPES.set(SERIAL_SCOPES.get() - 1);
    }
}

/// Whether a [`SerialScope`] is open on this thread (an operation with its
/// own region-like split, such as simplify's argument map, keeps to its
/// serial path then).
pub fn in_serial_scope() -> bool {
    SERIAL_SCOPES.get() != 0
}

/// The Dummy numbers a region took: Dummies numbered on the calling
/// thread while [`DummiesMade::count`] runs, and on the workers of the
/// regions it starts (the count travels with the thread state), including
/// those numbered outside any task's own work.
#[derive(Default)]
pub struct DummiesMade(std::sync::Arc<std::sync::atomic::AtomicU64>);

impl DummiesMade {
    /// `f()`, counting the Dummies it numbers here (and in an enclosing
    /// count too).
    pub fn count<T>(&self, f: impl FnOnce() -> T) -> T {
        struct Restore<'a> {
            made: &'a DummiesMade,
            before: u64,
            outer: Option<std::sync::Arc<std::sync::atomic::AtomicU64>>,
        }
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                let outer = self.outer.take();
                if let Some(outer) = &outer {
                    let made = self.made.get() - self.before;
                    outer.fetch_add(made, std::sync::atomic::Ordering::Relaxed);
                }
                crate::expr::replace_dummy_counter(outer);
            }
        }
        let _restore = Restore {
            made: self,
            before: self.get(),
            outer: crate::expr::replace_dummy_counter(Some(self.0.clone())),
        };
        f()
    }

    /// How many Dummies were numbered under [`DummiesMade::count`].
    pub fn get(&self) -> u64 {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Before a serial rerun: give back the numbers the region took after
    /// `start`, the Dummy count when it began, so that the rerun numbers
    /// its Dummies as the serial loop would. Not when another thread took a
    /// number meanwhile: the rerun then numbers on, and no number is issued
    /// twice (T0716).
    pub fn give_back(&self, start: u64) {
        crate::expr::rewind_dummy_count(start, start + self.get());
    }
}

/// Values whose expressions the Dummy watermark checks.
pub trait Exprs {
    /// Call `f` on each expression of the value.
    fn each_expr(&self, f: &mut dyn FnMut(&Expr) -> bool) -> bool;
}

impl Exprs for Expr {
    fn each_expr(&self, f: &mut dyn FnMut(&Expr) -> bool) -> bool {
        f(self)
    }
}

impl Exprs for Vec<Expr> {
    fn each_expr(&self, f: &mut dyn FnMut(&Expr) -> bool) -> bool {
        self.iter().any(f)
    }
}

/// The error of a region cancelled by [`bela_par::interrupt`].
fn interrupted() -> crate::error::Error {
    crate::interrupt::note_cut_short();
    crate::error::Error::Runtime(INTERRUPTED_MSG.into())
}

/// The message of a region's error after C's `bela_interrupt`.
pub const INTERRUPTED_MSG: &str = "interrupted (bela_interrupt)";

/// Whether a region may run here at all: more than one thread, not on a
/// worker, at least `items` >= 2. One thread-local and one atomic load;
/// callers test it before preparing anything, so that one thread costs
/// nothing.
#[inline]
pub fn may_run(items: usize) -> bool {
    items >= 2 && bela_par::threads() > 1 && !bela_par::in_worker()
}

/// `items.iter().map(f).collect()` on the pool, for an operation whose
/// caller keeps its own serial loop (one that may call the host, or that
/// raises errors in its own way): `Ok(None)` tells the caller to run that
/// loop. That happens when a region can't run ([`may_run`], `needs_host`),
/// when any task returns `None` (a failure: the serial loop then raises
/// the serial error), when a task leaves an error channel or warning full,
/// or when a result holds a Dummy created inside the region; the Dummy
/// numbers the tasks took are then given back (see
/// [`DummiesMade::give_back`]), so the serial loop numbers its Dummies as
/// it would have. `needs_host` is asked only once
/// a region could run, and should say whether any input (items or shared
/// operands) [`Expr::needs_host`]. An interrupt (or a task's panic) is
/// returned as the region's result.
pub fn try_map<I: Sync, T: Send + Exprs>(
    items: &[I],
    needs_host: impl FnOnce() -> bool,
    f: impl Fn(&I) -> Option<T> + Sync,
) -> Result<Option<Vec<T>>> {
    if !may_run(items.len()) || needs_host() {
        return Ok(None);
    }
    register();
    let dummies = crate::expr::dummy_count();
    let wait = |poll: &mut dyn FnMut(std::time::Duration) -> bool, cancel: &dyn Fn()| {
        crate::interrupt::wait(poll, cancel)
    };
    let opts = bela_par::Options {
        min_items: 2,
        wait: Some(&wait),
        interrupted: Some(&interrupted),
    };
    register();
    let made = DummiesMade::default();
    let r = made.count(|| {
        bela_par::map(items, &opts, |_, e| {
            // If the pool could not capture a scope, it calls us inline.
            // Leave that state (including pending channels) to the caller's
            // real serial path rather than speculatively evaluating here.
            if !bela_par::in_worker() {
                return Ok(None);
            }
            let r = f(e);
            if state::channels_pending() {
                clear_channels();
                return Ok(None);
            }
            Ok(r)
        })
    })?;
    let watermark = crate::expr::auto_dummy_index(dummies);
    let complete: Option<Vec<T>> = r.into_iter().collect();
    match complete {
        Some(out)
            if !out
                .iter()
                .any(|t| t.each_expr(&mut |e| has_dummy_from(e, watermark))) =>
        {
            Ok(Some(out))
        }
        _ => {
            made.give_back(dummies);
            Ok(None)
        }
    }
}

/// One speculative answer that can be used without replay. Automatic Dummy
/// allocations are committed only if the caller reaches this entry.
pub struct IndependentValue<T> {
    value: T,
    dummies: u64,
}

impl<T> IndependentValue<T> {
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> IndependentValue<U> {
        IndependentValue {
            value: f(self.value),
            dummies: self.dummies,
        }
    }

    pub fn accept(self) -> T {
        if self.dummies != 0 {
            crate::expr::skip_dummy_numbers(self.dummies);
        }
        self.value
    }
}

/// Speculate on independent requests that do not call the host. Reject an
/// individual answer if it failed, left a warning or pending error, or contains
/// a newly numbered Dummy. The caller must consume accepted answers and replay
/// rejected requests in input order. A failure to capture the calling thread
/// leaves every request for the caller.
pub fn try_map_independent<I: Sync, T: Send + Exprs>(
    items: &[I],
    f: impl Fn(&I) -> Option<T> + Sync,
) -> Result<Vec<Option<IndependentValue<T>>>> {
    if !may_run(items.len()) || crate::expr::dummy_counter().is_some() {
        return Ok(items.iter().map(|_| None).collect());
    }
    register();
    let start = crate::expr::dummy_count();
    let wait = |poll: &mut dyn FnMut(std::time::Duration) -> bool, cancel: &dyn Fn()| {
        crate::interrupt::wait(poll, cancel)
    };
    let opts = bela_par::Options {
        min_items: 2,
        wait: Some(&wait),
        interrupted: Some(&interrupted),
    };
    let made = DummiesMade::default();
    let results = made.count(|| {
        bela_par::map(items, &opts, |_, item| {
            if !bela_par::in_worker() {
                return Ok(None);
            }
            let local = DummiesMade::default();
            let value = local.count(|| f(item));
            if state::channels_pending() {
                clear_channels();
                return Ok(None);
            }
            Ok(value.map(|value| IndependentValue {
                value,
                dummies: local.get(),
            }))
        })
    });
    let mut results = match results {
        Ok(results) => results,
        Err(error) => {
            made.give_back(start);
            return Err(error);
        }
    };
    let watermark = crate::expr::auto_dummy_index(start);
    for result in &mut results {
        if result
            .as_ref()
            .is_some_and(|r| r.value.each_expr(&mut |e| has_dummy_from(e, watermark)))
        {
            *result = None;
        }
    }
    if !crate::expr::rewind_dummy_count(start, start + made.get()) {
        // Another thread allocated numbers in this interval. They cannot
        // be reused; the speculative numbers have already been counted.
        for result in results.iter_mut().flatten() {
            result.dummies = 0;
        }
    }
    Ok(results)
}

/// The total tree size (nodes visited, shared subtrees counted each time)
/// of `items` from which a cheap per-node operation (`diff`, `expand`,
/// `subs`, `xreplace`, `evalf` at low precision) is worth a region: about
/// 1 ms of work at about 0.05 us per node (design section 5).
pub const CHEAP_MIN_NODES: usize = 20_000;

/// Whether the tree size of `items` reaches `min` (stops counting there).
pub fn size_at_least(items: &[Expr], min: usize) -> bool {
    let mut left = min;
    let mut stack: Vec<&Expr> = items.iter().collect();
    while let Some(e) = stack.pop() {
        if left <= 1 {
            return true;
        }
        left -= 1;
        stack.extend(e.node().args().iter());
    }
    false
}

/// Empty the error channels and warnings a task left on this thread (its
/// region re-runs serially, which raises them where the serial loop
/// would).
fn clear_channels() {
    crate::build::clear_pending_errors();
    crate::ext::lifecycle::clear_channels();
}

/// Whether `e` holds an automatically numbered Dummy with an index of at
/// least `watermark` (one created inside the region).
fn has_dummy_from(e: &Expr, watermark: u64) -> bool {
    let mut seen = crate::hash::ExprSet::default();
    let mut stack = vec![e.clone()];
    while let Some(x) = stack.pop() {
        if !seen.insert(x.clone()) {
            continue;
        }
        if let crate::expr::Node::Symbol(s) = x.node()
            && let Some(i) = s.dummy_index()
            && i.to_i64().is_some_and(|i| i >= watermark as i64)
        {
            return true;
        }
        stack.extend(x.node().args().iter().cloned());
    }
    false
}

#[cfg(test)]
mod tests;
