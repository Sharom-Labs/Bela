//! A limit for the work of one step.

use bela_core::Result;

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
