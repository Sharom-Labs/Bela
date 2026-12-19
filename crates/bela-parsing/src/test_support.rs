//! Composition for owner unit tests; no upward kernel dependency.
pub(crate) fn install_subsystems() {
    bela_sets::install();
    crate::sympy::install();
    bela_matrices::install();
}
