//! Registration of the matrix expressions with the kernel's extension
//! points: the family-79 heads and their display rules, and the per-thread
//! `doit` and block-collapse settings that parallel regions must see at
//! their defaults.

/// Register the matrix expressions' hooks (idempotent and cheap: the
/// setters of their per-thread state call it).
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        bela_matrix::install();
        crate::ext::register(crate::ext::families::MAT, &super::family::MatrixFamily);
        bela_core::display::rules::register_family(
            crate::ext::families::MAT,
            &super::display::Rules,
        );
        crate::ext::lifecycle::register(&Lifecycle);
    });
}

/// The scoped `inv_expand` hint and block-collapse assumptions.
struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    fn clear_thread_memos(&self) {
        super::expressions::matpow::clear_memo();
    }

    fn state_at_default(&self) -> bool {
        super::expressions::blockcollapse::at_default() && super::expressions::doit::at_default()
    }
}
