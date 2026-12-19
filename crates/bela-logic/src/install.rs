//! Install Boolean algorithms without moving Boolean constructors upward.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Once;

/// Register logic services with the kernel (idempotent).
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        crate::normal_forms::install();
        bela_core::ext::boolean::register(|cx, expr, form, deep, force, dontcare| {
            cx.simplify_logic_run(expr, form, deep, force, dontcare)
        });
    });
}
