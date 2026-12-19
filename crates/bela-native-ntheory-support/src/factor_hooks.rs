//! Scope hooks through the neutral owned runner, preserving one allocation.
pub fn with_factor_cache<T>(c: &bela_native_base::Ctx<'_>, f: impl FnOnce() -> T) -> T {
    c.with_factor_cache(f)
}
