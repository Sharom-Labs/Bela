//! Construction memo invalidation; global and worker clears stay distinct.

use super::*;

/// How many times the construction memos were emptied ([`memo_epoch`]).
static MEMO_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A counter that changes whenever the construction memos are emptied
/// (`clear_cache()`, a change of a global parameter): an adapter's own
/// `cacheit`-style result cache is valid while it stays the same.
pub fn memo_epoch() -> u64 {
    MEMO_EPOCH.load(std::sync::atomic::Ordering::Relaxed)
}

/// Empty the construction memos (SymPy's `clear_cache`, which also runs
/// when a global parameter changes).
pub fn clear_memos() {
    MEMO_EPOCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    clear_thread_memos();
    crate::python_hash::clear_string_hashes();
}

/// Empty this thread's construction memos without changing
/// [`memo_epoch`] (a pool worker after a parallel task). The string hash
/// cache is kept: its values never change in a process, and refilling it
/// on a worker would take the host's lock for every string.
pub(crate) fn clear_thread_memos() {
    crate::pure::clear();
    pow::clear_memo();
    crate::display::text::clear_memo();
    assoc_memo::clear();
    ctor_memo::clear();
    crate::ext::lifecycle::clear_thread_memos();
    bela_ntheory::residue::clear_primitive_root_memo();
    crate::order::key_cache::clear();
    crate::order::terms::clear_memo();
    complex::clear_memo();
    func::clear_memo();
    compare::clear_memo();
    crate::assume::clear_retained();
    simp::clear_memo();
    factor_support::clear_memo();
    expand::clear_memo();
    derivative::clear_memo();
    derivative_subs::clear_memo();
    binder::clear_memo();
    has_free::clear_memo();
    // mpmath's quadrature tables are not cacheit construction memos:
    // SymPy's clear_cache() leaves them intact. The full native cache
    // purge (crate::clear_caches) still releases these bounded tables.
}
