//! The `ThreadState` capsule: the calling thread's settings, carried into
//! a parallel region's workers (design §1.2).
//!
//! Every `thread_local!` in the workspace is one of (see
//! `tests/thread_locals.txt`):
//!
//! - a **memo** or per-call scratch: correct per thread, and at its
//!   default between operations;
//! - a **setting**: captured here and installed around each task, or, for
//!   rarely used scoped state, required to be at its default (the region
//!   runs serially otherwise); the error channels count here too, and a
//!   task that leaves one full is re-run serially;
//! - **host** state: host callbacks and binding channels; while one is
//!   installed the region runs serially.

use std::any::Any;
use std::collections::HashMap;

use crate::build::memo::Flags;

/// The captured settings.
pub(crate) struct ThreadState {
    flags: Flags,
    mp_prec: i64,
    polys_config: HashMap<String, bela_polys_support::polyconfig::Value>,
    hensel: Option<bela_polys_support::hensel::HenselLifting>,
    digits_limit: usize,
    host_digits_limit: usize,
    fixed_seed: bool,
    depth: u32,
    allowance: u32,
    for_engine: bool,
    /// The region's [`super::DummiesMade`].
    dummies: Option<std::sync::Arc<std::sync::atomic::AtomicU64>>,
}

/// Capture this thread's state, or `None` when it can't leave the thread.
pub(crate) fn capture() -> Option<Box<dyn bela_par::Captured>> {
    if !serial_state_at_default() {
        return None;
    }
    Some(Box::new(ThreadState {
        flags: crate::build::memo::thread_flags(),
        mp_prec: bela_mp::special::thread_prec(),
        polys_config: bela_polys_support::polyconfig::snapshot(),
        hensel: bela_polys_support::hensel::hensel_lifting_override(),
        digits_limit: crate::display::digits::current_limit(),
        host_digits_limit: crate::display::digits::host_limit(),
        fixed_seed: crate::python_hash::fixed_seed(),
        depth: crate::recursion::depth(),
        allowance: bela_par::work::allowance(),
        for_engine: !crate::ext::simplify::for_user(),
        dummies: crate::expr::dummy_counter(),
    }))
}

/// Whether the state that isn't captured is at its default: no host
/// callback, scoped state or pending error on this thread.
pub(crate) fn serial_state_at_default() -> bool {
    !crate::pure::verifying()
        && !super::in_serial_scope()
        && crate::interrupt::limits_at_default()
        && !bela_ntheory::factor::scoped_hooks_installed()
        && !channels_pending()
        && crate::build::scoped_state_at_default()
        && crate::ext::lifecycle::state_at_default()
}

/// Whether an error or warning waits on this thread to be raised by the
/// caller of the current operation.
pub(crate) fn channels_pending() -> bool {
    crate::build::errors_pending() || crate::ext::lifecycle::channels_pending()
}

impl bela_par::Captured for ThreadState {
    fn install(&self) -> Box<dyn Any> {
        Box::new(Installed {
            flags: crate::build::memo::replace_thread_flags(self.flags),
            mp_prec: bela_mp::special::replace_thread_prec(self.mp_prec),
            polys_config: Some(bela_polys_support::polyconfig::restore(
                self.polys_config.clone(),
            )),
            hensel: {
                let old = bela_polys_support::hensel::hensel_lifting_override();
                bela_polys_support::hensel::set_hensel_lifting(self.hensel);
                old
            },
            digits_limit: crate::display::digits::replace_limit(self.digits_limit),
            host_digits_limit: crate::display::digits::replace_host_limit_snapshot(Some(
                self.host_digits_limit,
            )),
            fixed_seed: crate::python_hash::replace_fixed_seed(self.fixed_seed),
            depth: crate::recursion::replace_depth(self.depth),
            allowance: bela_par::work::replace_allowance(self.allowance),
            for_engine: crate::ext::simplify::replace_for_engine(self.for_engine),
            dummies: crate::expr::replace_dummy_counter(self.dummies.clone()),
        })
    }
}

/// The worker's previous state, restored when the task ends. The task's
/// error channels are emptied too: their content was reported (the task
/// is re-run serially) or there was none.
struct Installed {
    flags: Flags,
    mp_prec: i64,
    polys_config: Option<HashMap<String, bela_polys_support::polyconfig::Value>>,
    hensel: Option<bela_polys_support::hensel::HenselLifting>,
    digits_limit: usize,
    host_digits_limit: Option<usize>,
    fixed_seed: bool,
    depth: u32,
    allowance: u32,
    for_engine: bool,
    dummies: Option<std::sync::Arc<std::sync::atomic::AtomicU64>>,
}

impl Drop for Installed {
    fn drop(&mut self) {
        crate::build::memo::replace_thread_flags(self.flags);
        bela_mp::special::replace_thread_prec(self.mp_prec);
        if let Some(c) = self.polys_config.take() {
            bela_polys_support::polyconfig::restore(c);
        }
        bela_polys_support::hensel::set_hensel_lifting(self.hensel);
        crate::display::digits::replace_limit(self.digits_limit);
        crate::display::digits::replace_host_limit_snapshot(self.host_digits_limit);
        crate::python_hash::replace_fixed_seed(self.fixed_seed);
        crate::recursion::replace_depth(self.depth);
        bela_par::work::replace_allowance(self.allowance);
        crate::ext::simplify::replace_for_engine(self.for_engine);
        crate::expr::replace_dummy_counter(self.dummies.take());
        crate::build::clear_pending_errors();
        crate::ext::lifecycle::clear_channels();
    }
}

/// Empty a worker's memos after a region (registered with the pool).
pub(crate) fn clear_worker_memos() {
    crate::build::clear_thread_memos();
}
