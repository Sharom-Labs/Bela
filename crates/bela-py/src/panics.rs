//! Recovery from Rust panics. PyO3 turns a panic into `PanicException` at
//! the call boundary; the panic hook installed here first empties the
//! per-thread slots that hold an error until a result reaches Python, so
//! the computation the panic cut short can't make a later, unrelated call
//! raise (see `bela_core::unwind`).

use pyo3::prelude::*;
use std::sync::Once;

/// Panic mid-computation (raises `PanicException`), for the tests that
/// the engine stays usable afterwards.
#[pyfunction]
pub(crate) fn _panic_for_testing() {
    bela_core::unwind::panic_for_testing();
}

/// Install the hook (once per process), chained before the previous one.
pub(crate) fn install_hook() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            bela_core::unwind::recover_after_panic();
            crate::clear_callback_error();
            previous(info);
        }));
    });
}
