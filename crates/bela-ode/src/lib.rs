//! Differential equation solvers, separate from algebraic solving.

use bela_core::*;
use bela_solvers::{checksol, prelude, solve};

mod legacy;
pub mod ode;
pub mod pde;

#[cfg(test)]
mod memo_tests;
#[cfg(test)]
mod test_support;

/// Register the ODE memo with the kernel's existing cache lifecycle.
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        bela_core::ext::lifecycle::register(&Lifecycle);
        legacy::install();
    });
}

struct Lifecycle;
impl bela_core::ext::lifecycle::Subsystem for Lifecycle {
    fn clear_thread_memos(&self) {
        ode::single::clear_memo();
    }
}
