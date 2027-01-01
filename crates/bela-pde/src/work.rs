//! A limit for the work of one step.

use bela_core::{Error, Result};

/// Run `f` with at most `limit` of work, a count that is the same on every
/// machine; `None` when that was not enough, an error when the user stopped it.
pub fn within<T>(limit: u64, f: impl FnOnce() -> T) -> Result<Option<T>> {
    let f = std::panic::AssertUnwindSafe(f);
    let (result, used) = bela_par::work::limited(limit, || std::panic::catch_unwind(f));
    if used.is_some() {
        return Ok(Some(
            result.unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
        ));
    }
    // What stands in for a value that was not computed can end in an error or
    // a panic of its own.
    let _ = bela_core::take_pending_error();
    bela_core::interrupt::check_work()?;
    Ok(None)
}

/// What an attempt found; none for an error, except when the user stopped it.
pub fn attempt<T>(found: Result<Option<T>>) -> Result<Option<T>> {
    match found {
        Err(e @ (Error::Foreign(_) | Error::Memory)) => Err(e),
        Err(_) => {
            let _ = bela_core::take_pending_error();
            bela_core::interrupt::check()?;
            Ok(None)
        }
        found => found,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attempt_with_an_error_finds_nothing() {
        assert_eq!(attempt(Ok(Some(3))).expect("no error"), Some(3));
        let failed: Result<Option<i32>> = Err(Error::ZeroDenominator);
        assert_eq!(attempt(failed).expect("no error"), None);
        assert!(attempt::<i32>(Err(Error::Memory)).is_err());
    }
}
