//! Missing evaluation services are configuration errors, not mathematical
//! "unknown" answers. Keep them on the existing stamped error channel so a
//! trial algorithm cannot swallow them with `.ok()` or Unsupported handling.

use crate::{Error, Result};

const PREFIX: &str = "uninstalled kernel hook: ";

#[cold]
pub(crate) fn missing(owner: &str, operation: &str) -> Error {
    let error = Error::Runtime(format!(
        "{PREFIX}{operation} requires {owner}; install that owner or call bela_engine::install_all() before evaluation"
    ));
    crate::build::defer_missing_owner(error.clone());
    error
}

pub(crate) fn unavailable<T>(owner: &str, operation: &str) -> Option<T> {
    let _ = missing(owner, operation);
    None
}

/// Checked arithmetic must not return a successful unevaluated result after
/// a required hook failed. Existing mathematical errors keep their original
/// boundary/precedence; the new configuration diagnostic remains latched until
/// the external pending-error drain, even if this Result is discarded.
#[inline]
pub(crate) fn checked<T>(value: T) -> Result<T> {
    if bela_mp::mpf::error_maybe_pending()
        && let Some(error) = crate::build::take_missing_hook_error()
    {
        return Err(error);
    }
    Ok(value)
}
