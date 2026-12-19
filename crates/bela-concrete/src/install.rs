//! Registration of the summation subsystem with the kernel.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::build::concrete_doit::{ConcreteDoit, register_doit};

/// Register `Sum.doit` and `Product.doit` with the kernel
/// (`build::concrete_doit`). Idempotent; the bindings call it at start-up
/// (`bela-py`'s module init, `bela_context_new`/`bela_context_global`).
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        register_doit(ConcreteDoit {
            sum: |c, e, deep| c.concrete_sum_doit(e, deep),
            product: |c, e, deep| c.concrete_product_doit(e, deep),
        });
    });
}
