//! Formal-series' canonical Coeff head, contributed without runtime importing
//! series or constructing a second head.
use crate::registry::{FunctionProvider, RuntimeExtensions};
fn known(name: &str) -> Option<bela_core::raw::FunctionRef> {
    (name == "Coeff")
        .then(|| bela_core::raw::FunctionRef::Head(bela_series::formal::coeff_head().clone()))
}
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    function_providers: &[FunctionProvider {
        key: "series.formal.Coeff",
        lookup: known,
    }],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
