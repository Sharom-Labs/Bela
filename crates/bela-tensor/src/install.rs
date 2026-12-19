//! Registration of the tensor subsystem with the kernel's extension points:
//! the families of its classes, and the element hook of explicit arrays.
#[allow(unused_imports)]
use crate::prelude::*;

static ONCE: std::sync::Once = std::sync::Once::new();

/// Whether tensor classes and their printer rules have been installed.
/// Used by the code printer without installing tensor implicitly.
pub fn is_installed() -> bool {
    ONCE.is_completed()
}

/// Register the tensor subsystem's hooks (idempotent and cheap: the bindings
/// call it at start-up, and the constructors of tensor nodes and native
/// arrays before building one).
pub fn install() {
    ONCE.call_once(|| {
        crate::install_index_analysis();
        use crate::ext::{families, register};
        register(families::ARR_EXPR, &super::families::ArrExprFamily);
        register(families::TENS, &super::families::TensFamily);
        crate::indexed::register_array_element(super::array::expr::array_element);
        super::print::install();
        crate::ext::lifecycle::register(&Lifecycle);
    });
}

/// Per-thread state of the tensor classes (`TensorManager`'s commutation
/// groups, custom metrics, ...): work moves to another thread only while it
/// is at its default.
struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    fn state_at_default(&self) -> bool {
        super::tens::at_default() && super::tens::data_views::at_default()
    }
}
