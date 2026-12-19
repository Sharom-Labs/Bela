//! Kernel-owned options passed to power simplification services.

/// The `combine` option of `powsimp`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Combine {
    All,
    Exp,
    Base,
}
