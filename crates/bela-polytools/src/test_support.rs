//! Composition for owner tests; never an upward kernel dependency.

pub(crate) fn install_subsystems() {
    bela_evalf::install();
    bela_sets::install();
    bela_polys_factor::install();
    crate::install();
}
