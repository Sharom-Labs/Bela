//! Host interrupts in long native loops.
//!
//! A Python loop in SymPy can be stopped with Ctrl-C between any two
//! bytecodes; the same loop ported to Rust runs without returning to the
//! interpreter. Loops that may run for a long time (or, as in SymPy, never
//! end) call [`check`] once per iteration, which runs the host's pending
//! signal handlers and fails with the exception one raises
//! (`KeyboardInterrupt`), so the loop stops where SymPy's would.
//!
//! On a worker of a parallel region, [`check`] never calls the host (a
//! host such as CPython runs signal handlers only on its main thread): it
//! reads the region's cancel token instead. The calling thread waits for
//! the workers through the host's [`install_wait`] hook, which runs the
//! signal handlers between polls and cancels the region when one raises.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};

static HOOK: OnceLock<fn() -> Result<()>> = OnceLock::new();

/// How the calling thread waits for a parallel region's workers: given a
/// poll that blocks for at most the given time and returns whether they
/// are done, and a `cancel` for the region, wait until a poll returns true
/// (also after cancelling), failing with what made it cancel.
pub type WaitHook = fn(&mut dyn FnMut(Duration) -> bool, &dyn Fn()) -> Result<()>;

static WAIT: OnceLock<WaitHook> = OnceLock::new();

/// Install the host's signal check (`PyErr_CheckSignals`). Without a host,
/// [`check`] never fails.
pub fn install(hook: fn() -> Result<()>) {
    let _ = HOOK.set(hook);
    bela_par::work::install_poll(stopped_by_host);
}

/// Install the host's wait for a parallel region (the Python binding
/// releases the GIL and runs the signal handlers between polls). Without
/// one the caller blocks until the workers are done.
pub fn install_wait(hook: WaitHook) {
    let _ = WAIT.set(hook);
}

/// The message of the error a cancelled region's tasks fail with (the
/// region itself returns the error that cancelled it).
pub const CANCELLED_MSG: &str = "parallel region cancelled";

thread_local! { static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) }; }
thread_local! { static WORK: Cell<Option<Work>> = const { Cell::new(None) }; }
pub const DEADLINE_MSG: &str = "native work deadline expired";

#[derive(Clone, Copy)]
struct Work {
    remaining: usize,
    exhausted: bool,
    /// The cut-short events ([`note_cut_short`]) this scope and the scopes
    /// inside it recorded for running out of work.
    trips: u64,
}

/// Record that something cut the running computation short: an interrupt,
/// a cancelled region, a deadline or an exhausted work budget, also when a
/// caller catches the error and goes on with a weaker answer. Every memo
/// compares [`eval_stamp`](crate::build::func::eval_stamp) before and
/// after computing, and this changes it, so what such a run returned is
/// never stored (T0715).
///
/// The events of running out of work are forgiven when the outermost work
/// scope closes: a budget opened with none outside it is part of what its
/// caller computes (radsimp, a fullsimplify pass), so its weaker answer is
/// the answer at every call. A nested budget may start at the outer scope's
/// remaining fuel, so until then a memo inside must not keep what it cut.
pub fn note_cut_short() {
    crate::build::func::note_trips(1);
}

/// [`note_cut_short`] for running out of work (forgiven at the outermost
/// work scope's end).
fn note_out_of_work() {
    note_cut_short();
    WORK.with(|w| {
        if let Some(mut work) = w.get() {
            work.trips += 1;
            w.set(Some(work));
        }
    });
}

/// Bound a cooperative computation by work checkpoints rather than elapsed
/// time. Exhaustion is sticky even when a speculative algorithm catches an
/// interrupt and falls back. Nested scopes also spend their parent's fuel. The
/// limit is multiplied by the [allowance](bela_par::work::allowance).
pub fn with_work_limit<T>(limit: usize, f: impl FnOnce() -> T) -> (T, bool) {
    struct Restore {
        outer: Option<Work>,
        start: usize,
    }
    impl Drop for Restore {
        fn drop(&mut self) {
            let inner = WORK.get().expect("work scope is installed");
            if self.outer.is_none() {
                crate::build::func::forgive_trips(inner.trips);
            }
            WORK.set(self.outer.map(|mut outer| {
                outer.remaining -= self.start - inner.remaining;
                outer.exhausted |= inner.exhausted && outer.remaining == 0;
                outer.trips += inner.trips;
                outer
            }));
        }
    }
    let limit = limit.saturating_mul(bela_par::work::allowance() as usize);
    let outer = WORK.get();
    let start = outer.map_or(limit, |outer| limit.min(outer.remaining));
    WORK.set(Some(Work {
        remaining: start,
        exhausted: outer.is_some_and(|outer| outer.exhausted),
        trips: 0,
    }));
    let _restore = Restore { outer, start };
    let result = f();
    let exhausted = WORK.get().expect("work scope is installed").exhausted;
    if exhausted {
        // The caller gives a weaker answer on this flag, even when nothing
        // inside reached a checkpoint (an inherited exhaustion).
        note_out_of_work();
    }
    (result, exhausted)
}

/// Opt-in cooperative deadline. Nested scopes cannot extend a caller's budget.
pub fn with_deadline<T>(deadline: Instant, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Instant>);
    impl Drop for Restore {
        fn drop(&mut self) {
            DEADLINE.set(self.0);
        }
    }
    let old = DEADLINE.get();
    DEADLINE.set(Some(old.map_or(deadline, |outer| outer.min(deadline))));
    let _restore = Restore(old);
    f()
}

pub(crate) fn limits_at_default() -> bool {
    DEADLINE.get().is_none() && WORK.get().is_none()
}

pub fn check_deadline() -> Result<()> {
    if DEADLINE.get().is_some_and(|end| Instant::now() >= end) {
        note_cut_short();
        Err(Error::Unsupported(DEADLINE_MSG.into()))
    } else {
        Ok(())
    }
}

/// Spend one unit at a cooperative work checkpoint, then check the safety deadline.
pub fn check_work() -> Result<()> {
    if let Some(mut work) = WORK.get() {
        if work.remaining == 0 {
            work.exhausted = true;
        } else {
            work.remaining -= 1;
        }
        WORK.set(Some(work));
        if work.exhausted {
            note_out_of_work();
            return Err(Error::Unsupported("native work budget exhausted".into()));
        }
    }
    check_deadline()
}

/// Run the host's pending signal handlers, failing with what they raise.
pub fn check() -> Result<()> {
    check_work()?;
    check_signals()
}

/// [`check`] for a loop that isn't a work checkpoint: how much a caller's
/// budget allows doesn't change with it.
pub fn check_signals() -> Result<()> {
    if let Some(cancelled) = bela_par::worker_cancel_requested() {
        return if cancelled {
            note_cut_short();
            Err(Error::Unsupported(CANCELLED_MSG.into()))
        } else {
            Ok(())
        };
    }
    check_host()
}

fn check_host() -> Result<()> {
    if let Some(error) = RAISED.with_borrow(|raised| raised.as_ref().and_then(Clone::clone)) {
        return Err(error);
    }
    match HOOK.get() {
        Some(hook) => hook().inspect_err(|e| {
            note_cut_short();
            RAISED.with_borrow_mut(|raised| {
                if let Some(raised @ None) = raised {
                    *raised = Some(e.clone());
                }
            });
        }),
        None => Ok(()),
    }
}

/// Whether the host raised an error in this thread's [`with_host_error`]
/// (asking it again), or the region of this worker was cancelled. False
/// outside one: the error would be lost.
fn stopped_by_host() -> bool {
    if let Some(cancelled) = bela_par::worker_cancel_requested() {
        if cancelled {
            note_cut_short();
        }
        return cancelled;
    }
    match RAISED.with_borrow(|raised| raised.as_ref().map(Option::is_some)) {
        None => false,
        Some(true) => true,
        Some(false) => check_host().is_err(),
    }
}

thread_local! {
    /// The first error the host's hook raised, while [`with_host_error`] runs.
    static RAISED: std::cell::RefCell<Option<Option<Error>>> =
        const { std::cell::RefCell::new(None) };
}

/// A memo opened during cancellation must not keep a fallback as its answer.
pub(crate) fn host_error_pending() -> bool {
    RAISED.with_borrow(|raised| raised.as_ref().is_some_and(Option::is_some))
}

/// Whether this thread's computation was cut short, by the user or by a limit
/// on its work. A panic after that is no error: it is caught, and its message
/// is not shown. This is asked while a panic starts, so it never panics.
pub fn cut_short() -> bool {
    bela_par::work::at_limit()
        || RAISED
            .try_with(|raised| {
                let raised = raised.try_borrow();
                raised.is_ok_and(|raised| raised.as_ref().is_some_and(Option::is_some))
            })
            .unwrap_or(false)
}

/// The result of `f`, and the host's error (`KeyboardInterrupt`) if one was
/// raised meanwhile: for a caller that takes any failure of `f` as "no
/// answer", which must still end when the user stops it.
pub fn with_host_error<T>(f: impl FnOnce() -> T) -> (T, Option<Error>) {
    struct Restore(Option<Option<Error>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let raised = RAISED.replace(self.0.take()).flatten();
            if RAISED.with_borrow(Option::is_none) {
                bela_par::work::resume();
            }
            // `f` was left by unwinding (`leave_if_stopped`): the error is the
            // outer scope's now.
            if raised.is_some() {
                RAISED.with_borrow_mut(|outer| {
                    if let Some(outer @ None) = outer {
                        *outer = raised;
                    }
                });
            }
        }
    }
    let errors_were_pending = crate::build::errors_pending();
    let previous = RAISED.with_borrow(|raised| raised.as_ref().and_then(Clone::clone));
    let mut restore = Restore(RAISED.replace(Some(previous)));
    if restore.0.is_none() {
        bela_par::work::begin();
    }
    let result = f();
    let stopped = RAISED.take().flatten();
    if let Some(error) = &stopped {
        // An infallible constructor may have deferred an error while the
        // stopped computation was still unwinding. The interrupt wins.
        if !errors_were_pending {
            crate::build::clear_pending_errors();
            bela_mp::mpf::clear_error_maybe_pending();
        }
        if let Some(outer @ None) = &mut restore.0 {
            *outer = Some(error.clone());
        }
    }
    (result, stopped)
}

pub use bela_par::work::staying;

/// `f()`, which [`bela_par::work::stop`] ends when the host stops it. Unlike in
/// [`stoppable`], no step of arithmetic is left by unwinding: `f` may be called
/// from the host and call it.
pub fn watched<T>(f: impl FnOnce() -> T) -> Result<T> {
    if RAISED.with_borrow(Option::is_some) {
        return Ok(f());
    }
    match with_host_error(|| caught(f)) {
        (_, Some(error)) => Err(error),
        (value, None) => Ok(value.unwrap_or_else(|panic| resume_unwind(panic))),
    }
}

/// `f()`, or what it panics with. Once the user stopped it, stand-ins for what
/// wasn't computed can contradict each other; the interrupt is the result then.
fn caught<T>(f: impl FnOnce() -> T) -> std::thread::Result<T> {
    catch_unwind(AssertUnwindSafe(f))
}

/// `f()`, ended when the host stops it (`KeyboardInterrupt`), also where only
/// [`bela_par::work::stop`] is asked and any failure is taken as "no answer".
/// Inside another such computation the error is that one's, too.
pub fn stoppable<T>(f: impl FnOnce() -> T) -> Result<T> {
    if RAISED.with_borrow(Option::is_some) {
        return match bela_par::work::leaving(f) {
            Some(value) => Ok(value),
            None => Err(RAISED
                .with_borrow(|raised| raised.as_ref().and_then(Clone::clone))
                .unwrap_or_else(cancelled)),
        };
    }
    let errors_were_pending = crate::build::errors_pending();
    let (value, stopped) = with_host_error(|| caught(|| bela_par::work::leaving(f)));
    if let Some(error) = stopped {
        return Err(error);
    }
    match value.unwrap_or_else(|panic| resume_unwind(panic)) {
        Some(value) => Ok(value),
        None => {
            if !errors_were_pending {
                crate::build::clear_pending_errors();
                bela_mp::mpf::clear_error_maybe_pending();
            }
            Err(cancelled())
        }
    }
}

fn cancelled() -> Error {
    Error::Unsupported(CANCELLED_MSG.into())
}

/// Whether `deadline` has passed, for a computation that stops itself at
/// its own deadline: a passed deadline is recorded as [`note_cut_short`].
pub fn deadline_passed(deadline: Option<Instant>) -> bool {
    let passed = deadline.is_some_and(|end| Instant::now() >= end);
    if passed {
        note_cut_short();
    }
    passed
}

/// Wait for a region's workers (see [`install_wait`]).
pub(crate) fn wait(poll: &mut dyn FnMut(Duration) -> bool, cancel: &dyn Fn()) -> Result<()> {
    match WAIT.get() {
        Some(wait) => wait(poll, cancel).inspect_err(|_| note_cut_short()),
        None => {
            while !poll(Duration::from_millis(100)) {}
            Ok(())
        }
    }
}
