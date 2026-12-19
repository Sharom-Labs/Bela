//! SymPy's module-level `sieve` (`sympy.ntheory.generate.sieve`): the
//! process-wide tables that SymPy's functions grow as they draw
//! `sieve.primerange(a, b)` (`factorint`'s trial division, `pollard_pm1`,
//! `ecm`, `qs`, the factorial's prime swing), so `sieve._list` afterwards
//! is SymPy's. The adapters' `sieve` object (`bela_native::sieve::global`)
//! holds these same tables.

use std::sync::{Mutex, MutexGuard, OnceLock};

use super::state::Sieve;

/// The largest bound the engine grows the shared tables to: SymPy's own
/// `sieve` would be asked for more only by inputs whose sieve would not fit
/// in memory; past it the callers keep their own prime lists.
pub const GROWTH_LIMIT: u64 = 1 << 32;

/// The tables of SymPy's `sieve`, locked.
pub fn global() -> MutexGuard<'static, Sieve> {
    static G: OnceLock<Mutex<Sieve>> = OnceLock::new();
    G.get_or_init(|| Mutex::new(Sieve::new(1_000_000)))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// `sieve.extend(n)`, when `n` is within [`GROWTH_LIMIT`]. A sieve whose
/// `sieve_interval` a caller set to something unusable is left as it is
/// (the engine's results do not depend on it).
pub fn extend(n: u64) {
    if n <= GROWTH_LIMIT {
        let _ = global().extend(i128::from(n));
    }
}

/// `list(sieve.primerange(a, b))`: the shared tables grown to `b`, then
/// the primes in `[a, b)`; None past [`GROWTH_LIMIT`] (or for a sieve a
/// caller made unusable), where the caller lists the primes itself.
pub fn primerange(a: u64, b: u64) -> Option<Vec<u64>> {
    if b > GROWTH_LIMIT {
        return None;
    }
    global()
        .primerange(i128::from(a.max(2)), i128::from(b))
        .ok()
}

/// The primes in `[a, b)` as SymPy's `sieve.primerange(a, b)` draws them:
/// the shared tables grown to `b` first.
pub fn sieve_primes(a: u64, b: u64) -> Vec<u64> {
    primerange(a, b).unwrap_or_else(|| super::primes_in(a, b))
}
