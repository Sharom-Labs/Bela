//! Canonical function-class lookup. Concrete definitions and their process-wide
//! head identities are supplied by immutable owner registrations.
use bela_core::Func;
use bela_core::raw::FunctionRef;

pub fn known(name: &str) -> Option<FunctionRef> {
    if let Some(f) = Func::from_name(name) {
        return Some(FunctionRef::Builtin(f));
    }
    // Cache immutable provider order, not mutable function/domain state.
    // Service-only bundles must not add work to every class lookup.
    static PROVIDERS: std::sync::OnceLock<Vec<&'static crate::registry::FunctionProvider>> =
        std::sync::OnceLock::new();
    PROVIDERS
        .get_or_init(|| {
            crate::registry::extensions()
                .iter()
                .flat_map(|e| e.function_providers)
                .collect()
        })
        .iter()
        .find_map(|provider| (provider.lookup)(name))
}
