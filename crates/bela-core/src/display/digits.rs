//! The host's configurable limit on decimal integer formatting.

use num_bigint::BigInt;
use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

static NATIVE_BUILTIN_LIMIT: AtomicUsize = AtomicUsize::new(4300);

/// Active builtin int repr/str limit. A registered embedding host owns its
/// live setting; standalone native callers default to CPython's 4300 digits.
pub fn builtin_limit() -> usize {
    if let Some(limit) = HOST_LIMIT_SNAPSHOT.with(Cell::get) {
        return limit;
    }
    HOST_LIMIT.get().map_or_else(
        || NATIVE_BUILTIN_LIMIT.load(Ordering::Relaxed),
        |query| query(),
    )
}

pub fn set_builtin_limit(limit: i32) -> crate::Result<()> {
    if limit != 0 && limit < 640 {
        return Err(crate::Error::InvalidArgument(
            if crate::cpython::minor() >= 14 {
                "maxdigits must be >= 640 or 0 for unlimited"
            } else {
                "maxdigits must be 0 or larger than 640"
            }
            .into(),
        ));
    }
    if HOST_LIMIT.get().is_some() {
        return Err(crate::Error::Unsupported(
            "integer string limit is managed by the embedding host".into(),
        ));
    }
    NATIVE_BUILTIN_LIMIT.store(limit as usize, Ordering::Relaxed);
    Ok(())
}

static HOST_LIMIT: OnceLock<fn() -> usize> = OnceLock::new();

/// Install the embedding host's live integer-to-decimal conversion setting.
/// Native Rust callers keep unlimited formatting unless a host opts in.
pub fn install_host_limit(query: fn() -> usize) {
    let _ = HOST_LIMIT.set(query);
}

/// The host's live limit (what [`DecimalDigitsGuard::for_host`] installs),
/// for keying caches of results that format integers.
pub fn host_limit() -> usize {
    if let Some(limit) = HOST_LIMIT_SNAPSHOT.with(Cell::get) {
        return limit;
    }
    HOST_LIMIT.get().map_or(0, |query| query())
}

/// Current scoped limit, also used in caches of formatted names.
pub fn current_limit() -> usize {
    LIMIT.with(Cell::get)
}

thread_local! {
    static LIMIT: Cell<usize> = const { Cell::new(0) };
    /// The host's limit as the caller of a parallel region read it, on
    /// the region's workers, so they never call the host (see
    /// `crate::par`); `None` elsewhere.
    static HOST_LIMIT_SNAPSHOT: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Replace this thread's snapshot of the host's limit, returning the old.
pub(crate) fn replace_host_limit_snapshot(limit: Option<usize>) -> Option<usize> {
    HOST_LIMIT_SNAPSHOT.with(|l| l.replace(limit))
}

/// Replace the scoped limit, returning the old one (a parallel region
/// carries the caller's limit to its workers, see `crate::par`).
pub(crate) fn replace_limit(limit: usize) -> usize {
    LIMIT.with(|l| l.replace(limit))
}

/// A scoped host integer-formatting limit. Zero means unlimited (the native
/// default); Python bindings set this from sys.get_int_max_str_digits().
pub struct DecimalDigitsGuard(usize);

impl DecimalDigitsGuard {
    pub fn for_host() -> Self {
        Self::new(host_limit())
    }

    pub fn new(limit: usize) -> Self {
        Self(LIMIT.with(|slot| slot.replace(limit)))
    }
}

impl Drop for DecimalDigitsGuard {
    fn drop(&mut self) {
        LIMIT.with(|slot| slot.set(self.0));
    }
}

pub(crate) fn integer_string(value: &BigInt) -> String {
    match checked_integer_string(value, LIMIT.with(Cell::get)) {
        Ok(text) => text,
        Err(error) => {
            // Display cannot return fmt::Error: formatting to String would
            // panic. The enclosing host printer raises this deferred error.
            crate::build::defer_error(error);
            String::new()
        }
    }
}

pub fn checked_integer_string(value: &BigInt, limit: usize) -> crate::Result<String> {
    if limit == 0 {
        return Ok(value.to_string());
    }
    // Reject clearly oversized values without first allocating their decimal
    // expansion. Near the boundary, compute the exact digit count.
    let lower = ((value.bits().saturating_sub(1) as f64) * std::f64::consts::LOG10_2) as usize + 1;
    let text = if lower <= limit {
        Some(value.to_string())
    } else {
        None
    };
    if let Some(text) = text {
        if text.len() - usize::from(text.starts_with('-')) <= limit {
            return Ok(text);
        }
    }
    Err(crate::Error::InvalidArgument(format!(
        "Exceeds the limit ({limit} digits) for integer string conversion; use sys.set_int_max_str_digits() to increase the limit"
    )))
}

#[cfg(test)]
#[path = "digits/tests.rs"]
mod tests;
