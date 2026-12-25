//! Stopping a long search from the host: the loops over cosets, which for
//! an infinite group only end at a limit, call [`check`].

use std::sync::OnceLock;

use crate::{Error, Result};

/// The message of the error a stopped search fails with.
pub const INTERRUPTED: &str = "interrupted";

static POLL: OnceLock<fn() -> bool> = OnceLock::new();

/// Install the host's poll, which returns true when the search must stop.
pub fn install(poll: fn() -> bool) {
    let _ = POLL.set(poll);
}

/// An error when the host wants the search to stop.
pub fn check() -> Result<()> {
    match POLL.get() {
        Some(poll) if poll() => Err(Error::value(INTERRUPTED)),
        _ => Ok(()),
    }
}
