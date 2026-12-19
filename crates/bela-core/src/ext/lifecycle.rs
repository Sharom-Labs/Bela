//! Per-thread state and caches of subsystems, which kernel operations that
//! reset or move work between threads must know about.

use std::sync::OnceLock;

/// A subsystem's lifecycle hooks. Called on cold paths only.
pub trait Subsystem: Send + Sync + 'static {
    /// Empty this thread's caches (a pool worker after a parallel task).
    fn clear_thread_memos(&self) {}

    /// Whether this thread's state of the subsystem is at its default, so
    /// that work can move to another thread without it.
    fn state_at_default(&self) -> bool {
        true
    }

    /// Whether diagnostics (warnings) wait on this thread to be raised by
    /// the caller of the current operation.
    fn channels_pending(&self) -> bool {
        false
    }

    /// Drop the diagnostics waiting on this thread (a parallel task's
    /// region re-runs serially, which issues them again).
    fn clear_channels(&self) {}
}

const SLOTS: usize = 16;

static SUBSYSTEMS: [OnceLock<&'static dyn Subsystem>; SLOTS] = [const { OnceLock::new() }; SLOTS];

/// Register a subsystem (once; the subsystem's `install` calls this).
pub fn register(s: &'static dyn Subsystem) {
    for slot in &SUBSYSTEMS {
        if slot.set(s).is_ok() {
            return;
        }
    }
    panic!("too many subsystems");
}

fn each() -> impl Iterator<Item = &'static dyn Subsystem> {
    SUBSYSTEMS.iter().map_while(|s| s.get().copied())
}

/// Every registered subsystem's [`Subsystem::clear_thread_memos`].
pub fn clear_thread_memos() {
    each().for_each(|s| s.clear_thread_memos());
}

/// Whether every registered subsystem's state is at its default.
pub fn state_at_default() -> bool {
    each().all(|s| s.state_at_default())
}

/// Whether a registered subsystem has diagnostics waiting on this thread.
pub fn channels_pending() -> bool {
    each().any(|s| s.channels_pending())
}

/// Every registered subsystem's [`Subsystem::clear_channels`].
pub fn clear_channels() {
    each().for_each(|s| s.clear_channels());
}
