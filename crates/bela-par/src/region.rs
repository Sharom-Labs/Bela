//! Regions: index-ordered maps and races over the pool (design §3, §4).

use std::any::Any;
use std::cell::RefCell;
use std::convert::Infallible;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::Duration;

use rayon::prelude::*;

use crate::pool::{Active, in_worker, pool};
use crate::size::threads;

/// A calling thread's state, captured to be installed around each task on
/// a worker.
pub trait Captured: Send + Sync {
    /// Install the state on the current (worker) thread. Dropping the
    /// returned guard restores what was there.
    fn install(&self) -> Box<dyn Any>;
}

/// Captures the calling thread's state, or `None` when it can't leave the
/// thread (a host callback is installed, say): the region then runs
/// serially.
pub type Capture = fn() -> Option<Box<dyn Captured>>;

struct Hooks {
    name: &'static str,
    capture: Capture,
    clear: fn(),
}

static REGISTRY: RwLock<Vec<Hooks>> = RwLock::new(Vec::new());

/// How many regions ran on the pool (rather than serially).
static REGIONS: AtomicUsize = AtomicUsize::new(0);

/// How many regions have run on the pool in this process (tests use it to
/// tell a parallel run from a serial fallback).
pub fn regions_run() -> usize {
    REGIONS.load(Ordering::Relaxed)
}

/// Register a capture of thread state and a clear of thread memos under
/// `name` (registering a name again does nothing). Each region captures
/// on the caller and installs around every task; the clear runs on the
/// worker after each task, so workers hold no memos between regions (and
/// `clear_cache()` has nothing to reach there).
pub fn register(name: &'static str, capture: Capture, clear: fn()) {
    add(name, capture, clear, false);
}

/// [`register`], ahead of every other registration: its state is
/// installed first and restored last around each task, so the others'
/// installs and restores run with it in place.
pub fn register_first(name: &'static str, capture: Capture, clear: fn()) {
    add(name, capture, clear, true);
}

fn add(name: &'static str, capture: Capture, clear: fn(), first: bool) {
    let mut r = REGISTRY.write().unwrap_or_else(|e| e.into_inner());
    if r.iter().all(|h| h.name != name) {
        let hooks = Hooks {
            name,
            capture,
            clear,
        };
        if first {
            r.insert(0, hooks);
        } else {
            r.push(hooks);
        }
    }
}

fn capture_all() -> Option<Vec<Box<dyn Captured>>> {
    let r = REGISTRY.read().unwrap_or_else(|e| e.into_inner());
    r.iter().map(|h| (h.capture)()).collect()
}

fn clear_all() {
    let clears: Vec<fn()> = REGISTRY
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|h| h.clear)
        .collect();
    for c in clears {
        c();
    }
}

thread_local! {
    /// The cancel token of the region whose task this worker is running.
    static CANCEL: RefCell<Option<Arc<Cancel>>> = const { RefCell::new(None) };
}

/// On a worker running a region's task: whether the region was cancelled
/// (`Some(true)`); `None` elsewhere. The engine's interrupt check reads
/// this on workers instead of calling the host.
#[inline]
pub fn worker_cancel_requested() -> Option<bool> {
    CANCEL.with(|c| c.borrow().as_ref().map(|t| t.is_set()))
}

/// Whether the current task's region was cancelled.
pub fn cancelled() -> bool {
    worker_cancel_requested() == Some(true)
}

/// Waits for the workers, given a poll that blocks for at most the given
/// time and returns whether they are done, and a `cancel` that makes the
/// workers stop at their next interrupt check. It must return only once a
/// poll has returned true, also after cancelling (workers may need what
/// the waiting thread released, such as the GIL, to reach their check);
/// an error is then the region's result. The Python binding's wait
/// releases the GIL and runs the signal handlers between polls.
pub type Wait<'a, E> =
    &'a (dyn Fn(&mut dyn FnMut(Duration) -> bool, &dyn Fn()) -> Result<(), E> + Sync);

/// How a calling thread with no [`Wait`] of its own waits for its region:
/// given a poll that blocks for at most the given time and returns whether
/// the workers are done, it returns once a poll has returned true. The
/// Python binding's releases the GIL meanwhile (a worker may need it), and
/// runs no signal handlers: such regions (the number theory and polys
/// loops) have no interrupt checks, so a pending signal is handled when
/// the operation returns, as with the serial loop.
pub type ReleaseWait = fn(&mut dyn FnMut(Duration) -> bool);

static RELEASE_WAIT: std::sync::OnceLock<ReleaseWait> = std::sync::OnceLock::new();

/// Install the host's [`ReleaseWait`] (once per process).
pub fn install_release_wait(hook: ReleaseWait) {
    let _ = RELEASE_WAIT.set(hook);
}

/// How a region runs.
pub struct Options<'a, E> {
    /// Run serially below this many items (at least 2).
    pub min_items: usize,
    /// How the caller waits; `None` blocks, through the host's
    /// [`ReleaseWait`] when one is installed.
    pub wait: Option<Wait<'a, E>>,
    /// The error of a region cancelled by [`interrupt`] (C's
    /// `bela_interrupt`); without one, the tasks it skipped run serially.
    pub interrupted: Option<&'a (dyn Fn() -> E + Sync)>,
}

impl<E> Default for Options<'_, E> {
    fn default() -> Self {
        Options {
            min_items: 2,
            wait: None,
            interrupted: None,
        }
    }
}

/// Bumped by [`interrupt`]: a region whose entry epoch is older was
/// cancelled. Lock-free, so `interrupt` is async-signal-safe.
static INTERRUPT_EPOCH: AtomicU64 = AtomicU64::new(0);

/// How many regions are running now (any thread).
static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// A region's cancel token: stopped by its own wait, or by an
/// [`interrupt`] after the region started.
struct Cancel {
    stopped: AtomicBool,
    epoch: u64,
}

impl Cancel {
    fn new() -> Cancel {
        Cancel {
            stopped: AtomicBool::new(false),
            epoch: INTERRUPT_EPOCH.load(Ordering::Acquire),
        }
    }

    fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    fn is_set(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
            || INTERRUPT_EPOCH.load(Ordering::Acquire) != self.epoch
    }
}

/// Cancel every region running now, from any thread: their workers stop
/// at their next interrupt check, and each region fails with its
/// `interrupted` error. Returns how many regions were running. C's
/// `bela_interrupt`. Only atomic operations: safe in a signal handler (no
/// locks, no allocation).
pub fn interrupt() -> usize {
    INTERRUPT_EPOCH.fetch_add(1, Ordering::AcqRel);
    RUNNING.load(Ordering::Acquire)
}

/// Counts a region in [`RUNNING`] while it runs.
struct Running;

impl Running {
    fn enter() -> Running {
        RUNNING.fetch_add(1, Ordering::AcqRel);
        Running
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.fetch_sub(1, Ordering::AcqRel);
    }
}

/// The tasks' outcomes, once all are in, and its signal.
type Done<R, E> = (Mutex<Option<Vec<Outcome<R, E>>>>, Condvar);

enum Outcome<R, E> {
    Done(Result<R, E>),
    Panic(Box<dyn Any + Send>),
    Skipped,
}

/// `items.iter().enumerate().map(f).collect()`, on the pool when it pays.
/// Results come back in index order; the error or panic of the lowest
/// failing index is returned, as the serial loop would return it (later
/// tasks run, and their results are dropped).
pub fn map<T, R, E>(
    items: &[T],
    opts: &Options<'_, E>,
    f: impl Fn(usize, &T) -> Result<R, E> + Sync,
) -> Result<Vec<R>, E>
where
    T: Sync,
    R: Send,
    E: Send,
{
    run(items, opts, true, f)
}

/// [`map`], with the registered thread state captured and installed
/// around each task when `capture` (else the tasks must read no thread
/// state: [`map_plain`]).
fn run<T, R, E>(
    items: &[T],
    opts: &Options<'_, E>,
    capture: bool,
    f: impl Fn(usize, &T) -> Result<R, E> + Sync,
) -> Result<Vec<R>, E>
where
    T: Sync,
    R: Send,
    E: Send,
{
    let n = threads();
    if n <= 1 || items.len() < opts.min_items.max(2) || in_worker() {
        return serial(items, &f);
    }
    let states = if capture { capture_all() } else { Some(vec![]) };
    let Some(states) = states else {
        return serial(items, &f);
    };
    let Some(pool) = pool(n) else {
        return serial(items, &f);
    };
    let _active = Active::enter();
    REGIONS.fetch_add(1, Ordering::Relaxed);
    let running = Running::enter();
    let cancel = Arc::new(Cancel::new());
    let done: Done<R, E> = (Mutex::new(None), Condvar::new());
    let mut wait_error = None;
    pool.in_place_scope(|s| {
        s.spawn(|_| {
            let out: Vec<Outcome<R, E>> = items
                .par_iter()
                .enumerate()
                .map(|(i, t)| task(i, t, &states, &cancel, &f))
                .collect();
            *done.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(out);
            done.1.notify_all();
        });
        let mut poll = |timeout: Duration| {
            let g = done.0.lock().unwrap_or_else(|e| e.into_inner());
            if g.is_some() {
                return true;
            }
            let (g, _) = done
                .1
                .wait_timeout(g, timeout)
                .unwrap_or_else(|e| e.into_inner());
            g.is_some()
        };
        if let Some(wait) = opts.wait {
            let stop = || cancel.stop();
            if let Err(e) = wait(&mut poll, &stop) {
                stop();
                wait_error = Some(e);
            }
        } else if let Some(wait) = RELEASE_WAIT.get() {
            wait(&mut poll);
        }
    });
    // Decided while still counted as running: an interrupt after the
    // region has finished doesn't cancel it.
    let cancelled = cancel.is_set();
    drop(running);
    if let Some(e) = wait_error {
        return Err(e);
    }
    if cancelled && let Some(interrupted) = opts.interrupted {
        return Err(interrupted());
    }
    let outcomes = done
        .0
        .into_inner()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or_default();
    let mut out = Vec::with_capacity(outcomes.len());
    for (i, o) in outcomes.into_iter().enumerate() {
        match o {
            Outcome::Done(Ok(r)) => out.push(r),
            Outcome::Done(Err(e)) => return Err(e),
            Outcome::Panic(p) => resume_unwind(p),
            // Cancelled by `interrupt` with no error to report.
            Outcome::Skipped => out.push(f(i, &items[i])?),
        }
    }
    Ok(out)
}

fn serial<T, R, E>(items: &[T], f: &impl Fn(usize, &T) -> Result<R, E>) -> Result<Vec<R>, E> {
    items.iter().enumerate().map(|(i, t)| f(i, t)).collect()
}

fn task<T, R, E>(
    i: usize,
    t: &T,
    states: &[Box<dyn Captured>],
    cancel: &Arc<Cancel>,
    f: &(impl Fn(usize, &T) -> Result<R, E> + Sync),
) -> Outcome<R, E> {
    if cancel.is_set() {
        return Outcome::Skipped;
    }
    // A worker waiting in one region's join may run another region's task:
    // restore what was there rather than clearing.
    let outer = CANCEL.with(|c| c.borrow_mut().replace(cancel.clone()));
    let r = catch_unwind(AssertUnwindSafe(|| {
        let mut guards: Vec<Box<dyn Any>> = states.iter().map(|s| s.install()).collect();
        let r = f(i, t);
        while let Some(g) = guards.pop() {
            drop(g);
        }
        r
    }));
    // The worker's memos go with the task: nothing waits for workers after
    // a region (a broadcast would block on a worker busy with another
    // region's task, which may need a host lock the caller holds).
    let _ = catch_unwind(clear_all);
    CANCEL.with(|c| *c.borrow_mut() = outer);
    match r {
        Ok(r) => Outcome::Done(r),
        Err(p) => Outcome::Panic(p),
    }
}

/// The lowest `i < n` for which `f(i)` succeeds, with its value: the
/// serial loop's answer. In parallel, indices above a success found so far
/// are skipped and work done beyond the winner is discarded, so the winner
/// never depends on speed.
///
/// Like [`map_plain`], the tasks must read no thread state (settings,
/// memos, host hooks): nothing is captured or installed around them.
pub fn race<R: Send>(
    n: usize,
    min_items: usize,
    f: impl Fn(usize) -> Option<R> + Sync,
) -> Option<(usize, R)> {
    if threads() <= 1 || n < min_items.max(2) || in_worker() {
        return (0..n).find_map(|i| f(i).map(|r| (i, r)));
    }
    let best = AtomicUsize::new(usize::MAX);
    let indices: Vec<usize> = (0..n).collect();
    let opts = Options::<Infallible> {
        min_items,
        wait: None,
        interrupted: None,
    };
    let Ok(results) = run(&indices, &opts, false, |_, &i| {
        if i > best.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let r = f(i);
        if r.is_some() {
            best.fetch_min(i, Ordering::Relaxed);
        }
        Ok(r)
    });
    results
        .into_iter()
        .enumerate()
        .find_map(|(i, r)| r.map(|r| (i, r)))
}

/// `items.iter().map(f).collect()` for infallible work that reads no
/// thread state (settings, memos, host hooks): the number theory and polys
/// loops over word-size primes and integers. Like [`map`] with the default
/// options but `min_items`, except that nothing is captured or installed
/// around the tasks, so the caller's state (a `factorint` hook, say) never
/// keeps it serial.
pub fn map_plain<T: Sync, R: Send>(
    items: &[T],
    min_items: usize,
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let opts = Options::<Infallible> {
        min_items,
        wait: None,
        interrupted: None,
    };
    match run(items, &opts, false, |_, t| Ok(f(t))) {
        Ok(v) => v,
        Err(e) => match e {},
    }
}

#[cfg(test)]
mod tests;
