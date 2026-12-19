//! The Hensel strategy shared with the engine's parallel worker state.

use std::cell::Cell;

/// The Hensel lifting `dmp_zz_wang` uses for three or more variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HenselLifting {
    /// Sparse lifting, with Wang's as the fallback (the default).
    Sparse,
    /// Wang's dense lifting only.
    Wang,
}

thread_local! {
    static METHOD: Cell<Option<HenselLifting>> = const { Cell::new(None) };
}

/// The lifting `dmp_zz_wang` uses: set by [`set_hensel_lifting`], else by
/// the environment variable `BELA_EEZ_HENSEL_LIFTING` (`wang` or
/// `sparse`), else sparse. For benchmarks and tests; results never differ.
pub fn hensel_lifting() -> HenselLifting {
    METHOD.with(|m| m.get()).unwrap_or_else(|| {
        static ENV: std::sync::OnceLock<HenselLifting> = std::sync::OnceLock::new();
        *ENV.get_or_init(|| match std::env::var("BELA_EEZ_HENSEL_LIFTING") {
            Ok(v) if v.eq_ignore_ascii_case("wang") => HenselLifting::Wang,
            _ => HenselLifting::Sparse,
        })
    })
}

/// This thread's override of the lifting method, if any (captured for a
/// parallel region).
pub fn hensel_lifting_override() -> Option<HenselLifting> {
    METHOD.with(|m| m.get())
}

/// Override the lifting method on this thread (`None` restores the
/// default).
pub fn set_hensel_lifting(method: Option<HenselLifting>) {
    METHOD.with(|m| m.set(method));
}
