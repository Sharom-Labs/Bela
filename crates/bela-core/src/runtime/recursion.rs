//! Bounded native recursion.
//!
//! SymPy's algorithms recurse over the expression tree in Python, so a deep
//! enough expression raises `RecursionError` at Python's recursion limit.
//! The Rust ports recurse on the native stack, where running out is a
//! crash. The recursive functions that walk an expression run through
//! [`nested`] (or [`nested_or`]), which
//!
//! - counts the nesting, failing with `RecursionError` past [`MAX_DEPTH`]
//!   levels, a tree depth SymPy itself doesn't reach, and
//! - grows the stack on the heap when little of it is left, so the limit
//!   is reached before the stack runs out on any thread.

use crate::error::{Error, Result};
use std::cell::Cell;

#[cfg(target_os = "macos")]
#[path = "recursion/macos.rs"]
mod macos;

/// The message of the recursion error (raised as `RecursionError`).
pub const RECURSION_MSG: &str = "maximum recursion depth exceeded";

/// The message of the error of a computation that used up its work
/// ([`bela_par::work::limited`]).
pub const OUT_OF_WORK_MSG: &str = "work limit reached";

/// Nesting of the guarded functions beyond which bela raises
/// `RecursionError`. SymPy's tree walks take two or more Python frames a
/// level, so at its default recursion limit (1000) they fail at a few
/// hundred levels.
#[cfg(not(target_family = "wasm"))]
pub const MAX_DEPTH: u32 = 1000;

/// JavaScript engines have a separate stack for Wasm call frames that
/// `stacker` cannot grow. Leave room for unguarded helper frames as well.
#[cfg(target_family = "wasm")]
pub const MAX_DEPTH: u32 = 160;

/// What an ordinary level counts for. A level of a [`light`] walk counts for
/// 1, so that such a walk can go to `MAX_DEPTH * LEVEL` levels.
const LEVEL: u32 = 20;

/// Grow the stack when less than this is left...
const RED_ZONE: usize = 256 * 1024;
/// ... by a segment of this size.
const SEGMENT: usize = 4 * 1024 * 1024;

/// The per-thread guard state, in one thread-local so that a guarded level
/// costs one thread-local lookup to enter and one to leave (a lookup is a
/// call into the dynamic loader in a macOS extension module).
struct State {
    depth: Cell<u32>,
    /// How often the limit was hit (see [`trips`]).
    trips: Cell<u64>,
    /// Whether a function runs in [`attempt`].
    attempting: Cell<bool>,
    /// Set when the limit is hit, until the outermost level is left: the
    /// result is lost, so every guarded function fails at once instead of
    /// going on with what was cut short (which can take exponential time
    /// when nothing below can be cached).
    abort: Cell<bool>,
    /// The levels until the host is asked whether the user stopped it.
    until_asked: bela_par::work::Countdown,
    #[cfg(target_os = "macos")]
    main_stack: std::cell::OnceCell<Option<macos::MainStack>>,
}

thread_local! {
    static STATE: State = const {
        State {
            depth: Cell::new(0),
            trips: Cell::new(0),
            attempting: Cell::new(false),
            abort: Cell::new(false),
            until_asked: bela_par::work::Countdown::new(),
            #[cfg(target_os = "macos")]
            main_stack: std::cell::OnceCell::new(),
        }
    };
}

/// A counter of the times the limit was hit on this thread. A function
/// that caches what it computes compares it before and after: a change
/// means a result below was cut short and must not be cached.
#[inline]
pub fn trips() -> u64 {
    STATE.with(|s| s.trips.get())
}

/// This thread's nesting depth (captured for a parallel region, so a
/// worker fails at the same depth as the serial loop would).
pub(crate) fn depth() -> u32 {
    STATE.with(|s| s.depth.get())
}

/// Replace this thread's nesting depth, returning the old one, and clear
/// the abort flag: a parallel task starts at the caller's depth and ends
/// at the worker's, so the outermost level that clears the flag is never
/// left on the worker.
pub(crate) fn replace_depth(d: u32) -> u32 {
    STATE.with(|s| {
        s.abort.set(false);
        s.depth.replace(d)
    })
}

/// The error raised past the limit.
pub fn recursion_error() -> Error {
    Error::Unsupported(RECURSION_MSG.into())
}

/// Whether `e` is the error [`nested`] raises.
pub fn is_recursion_error(e: &Error) -> bool {
    matches!(e, Error::Unsupported(m) if m.starts_with(RECURSION_MSG))
}

/// Restores the depth when a level is left, also when unwinding.
struct Level(u32);

impl Drop for Level {
    fn drop(&mut self) {
        STATE.with(|s| {
            s.depth.set(self.0);
            if self.0 == 0 {
                s.abort.set(false);
            }
        });
    }
}

/// A computation begins (see [`bela_par::work::begin`]).
pub(crate) fn begin() {
    bela_par::work::begin();
    STATE.with(|s| s.until_asked.restart());
}

/// Whether one more guarded level would be allowed. A cached leaf may
/// return without stack growth only when this is true; otherwise it must
/// enter the normal guard to preserve abort and deferred-error behavior.
#[inline]
pub fn can_enter() -> bool {
    STATE.with(|s| s.depth.get() < MAX_DEPTH * LEVEL && !s.abort.get()) && !bela_par::work::stop()
}

/// For a loop or walk with steps of some size: fail once the work is used up
/// or the user stopped the computation ([`bela_par::work::stop`]).
#[inline]
pub fn go_on() -> Result<()> {
    if bela_par::work::stop() {
        return Err(Error::Unsupported(OUT_OF_WORK_MSG.into()));
    }
    Ok(())
}

/// Run one level of a recursive function, or fail with `RecursionError`
/// past [`MAX_DEPTH`] levels (the error is also deferred, see
/// [`crate::take_deferred_error`]).
pub fn nested<R>(f: impl FnOnce() -> R) -> Result<R> {
    nested_n(1, f)
}

/// [`nested`] for a level that counts as `weight` levels.
pub fn nested_n<R>(weight: u32, f: impl FnOnce() -> R) -> Result<R> {
    enter(weight * LEVEL, f)
}

/// [`nested`] for a walk that does little at each level (printing,
/// substitution, differentiation, facts), and so can go deeper.
pub fn light<R>(f: impl FnOnce() -> R) -> Result<R> {
    enter(1, f)
}

fn enter<R>(weight: u32, f: impl FnOnce() -> R) -> Result<R> {
    bela_par::work::charge(1);
    let in_scope = bela_par::work::scopes_open();
    if in_scope && bela_par::work::stop() {
        return Err(Error::Unsupported(OUT_OF_WORK_MSG.into()));
    }
    // The depth before this level, or whether the limit was hit just now
    // (rather than earlier, aborting).
    let entered = STATE.with(|s| {
        if s.abort.get() {
            return Err(false);
        }
        let d = s.depth.get();
        if d + weight > MAX_DEPTH * LEVEL {
            s.trips.set(s.trips.get() + 1);
            s.abort.set(true);
            return Err(true);
        }
        let ask = !in_scope && s.until_asked.due();
        s.depth.set(d + weight);
        #[cfg(target_os = "macos")]
        let grow = s
            .main_stack
            .get_or_init(macos::MainStack::current)
            .as_ref()
            .is_some_and(macos::MainStack::should_grow);
        #[cfg(not(target_os = "macos"))]
        let grow = false;
        Ok((d, grow, ask))
    });
    let (d, grow, ask) = match entered {
        Ok(entry) => entry,
        Err(hit) => {
            if hit {
                // Raised when the result reaches the caller, also if a
                // caller below swallows this error.
                crate::build::defer_error(recursion_error());
            }
            return Err(recursion_error());
        }
    };
    let _level = Level(d);
    if ask && bela_par::work::stop_now() {
        STATE.with(|s| s.until_asked.stay_due());
        return Err(Error::Unsupported(OUT_OF_WORK_MSG.into()));
    }
    Ok(if grow {
        stacker::grow(SEGMENT, f)
    } else {
        stacker::maybe_grow(RED_ZONE, SEGMENT, f)
    })
}

/// What a call from Python into a native method needs of the stack, with what
/// the method does before it calls Python again.
const CROSSING: usize = 128 * 1024;

/// Whether the stack has room for another call between Python and native code.
/// Before 3.14 Python's own limit counts such calls only, whatever they take
/// of the stack, and there is no way to give Python's frames more.
pub fn room_for_crossing() -> bool {
    #[cfg(target_os = "macos")]
    if STATE.with(|s| {
        s.main_stack
            .get_or_init(macos::MainStack::current)
            .as_ref()
            .is_some_and(|stack| stack.has_less_than(CROSSING))
    }) {
        return false;
    }
    stacker::remaining_stack().is_none_or(|left| left >= CROSSING)
}

/// One level of a walk that can't fail and so has no limit, an ordering for
/// example: it only gets more stack when little is left.
#[inline]
pub fn with_stack<R>(f: impl FnOnce() -> R) -> R {
    #[cfg(target_os = "macos")]
    if STATE.with(|s| {
        s.main_stack
            .get_or_init(macos::MainStack::current)
            .as_ref()
            .is_some_and(macos::MainStack::should_grow)
    }) {
        return stacker::grow(SEGMENT, f);
    }
    stacker::maybe_grow(RED_ZONE, SEGMENT, f)
}

/// [`with_stack`] for a thread whose thread-locals may be gone.
pub(crate) fn with_stack_at_exit<R>(f: impl FnOnce() -> R) -> R {
    stacker::maybe_grow(RED_ZONE, SEGMENT, f)
}

/// [`nested`] for functions that can't return an error: past the limit
/// the error is deferred (raised when the result reaches the caller) and
/// `fallback` is returned.
pub fn nested_or<R>(fallback: impl FnOnce() -> R, f: impl FnOnce() -> R) -> R {
    or_deferred(nested(f), fallback)
}

/// [`nested_or`] with a weight (see [`nested_n`]).
pub fn nested_n_or<R>(weight: u32, fallback: impl FnOnce() -> R, f: impl FnOnce() -> R) -> R {
    or_deferred(nested_n(weight, f), fallback)
}

/// [`nested_or`] for a [`light`] level.
pub fn light_or<R>(fallback: impl FnOnce() -> R, f: impl FnOnce() -> R) -> R {
    or_deferred(light(f), fallback)
}

fn or_deferred<R>(result: Result<R>, fallback: impl FnOnce() -> R) -> R {
    result.unwrap_or_else(|e| {
        crate::build::defer_error(e);
        fallback()
    })
}

/// `f()` for a question whose answer may be "unknown": `None` if the nesting
/// got too deep, without an error. Inside another `attempt`, or in a function
/// that is itself close to the limit, the result belongs to that one:
/// `Some(f())`.
pub fn attempt<R>(f: impl FnOnce() -> R) -> Option<R> {
    struct Attempt;
    impl Drop for Attempt {
        fn drop(&mut self) {
            STATE.with(|s| s.attempting.set(false));
        }
    }
    let own = STATE
        .with(|s| !s.attempting.get() && !s.abort.get() && s.depth.get() <= MAX_DEPTH * LEVEL / 2)
        && !crate::build::deferred_error_pending();
    if !own {
        return Some(f());
    }
    let before = trips();
    let result = {
        STATE.with(|s| s.attempting.set(true));
        let _attempt = Attempt;
        f()
    };
    if trips() == before {
        return Some(result);
    }
    STATE.with(|s| s.abort.set(false));
    if let Some(e) = crate::take_deferred_error()
        && !is_recursion_error(&e)
    {
        crate::build::defer_error(e);
    }
    None
}

#[cfg(test)]
#[path = "recursion/tests.rs"]
mod tests;

/// The depth of `e`'s tree (an atom is 1), counted on the shared DAG so a
/// tree exponentially larger than its DAG costs only its distinct nodes.
/// For loops that rebuild a deeper expression each step where SymPy's
/// per-step tree walk fails at its recursion limit and bela's cached
/// construction never walks the tree.
pub fn tree_depth(e: &crate::Expr) -> u32 {
    use std::collections::HashMap;
    let mut memo: HashMap<crate::Expr, u32> = HashMap::new();
    let mut stack = vec![(e.clone(), false)];
    while let Some((n, ready)) = stack.pop() {
        if memo.contains_key(&n) {
            continue;
        }
        if ready {
            let d = 1 + n.args().iter().map(|a| memo[a]).max().unwrap_or(0);
            memo.insert(n, d);
        } else {
            stack.push((n.clone(), true));
            for a in n.args() {
                if !memo.contains_key(a) {
                    stack.push((a.clone(), false));
                }
            }
        }
    }
    memo[e]
}
