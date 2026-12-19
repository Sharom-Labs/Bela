//! Shared setup for workspace Rust tests that exercise kernel hooks.
//!
//! `cfg(test)` does not reach library dependencies of a test harness. The
//! workspace runner opts those libraries in through `test-owners` and
//! enables their fixtures only in test processes. Keep bare-kernel tests
//! possible even when Cargo unifies the feature across several harnesses.

#[inline]
pub(crate) fn enabled() -> bool {
    #[cfg(test)]
    {
        true
    }
    #[cfg(not(test))]
    {
        static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ENABLED.get_or_init(|| std::env::var_os("BELA_TEST_OWNERS").is_some_and(|v| v == "1"))
    }
}
