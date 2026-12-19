//! Composition for owner unit tests; no upward kernel dependency.
pub(crate) fn install_subsystems() {
    bela_sets::install();
    bela_special::install();
    bela_polys_factor::install();
    bela_polytools::install();
    bela_matrix::install();
    crate::install();
}
