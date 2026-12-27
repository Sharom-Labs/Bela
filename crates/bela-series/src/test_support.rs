//! Owners reached by series unit tests. No dependency on the engine.
pub(crate) fn install_subsystems() {
    bela_evalf::install();
    bela_logic::install();
    bela_sets::install();
    bela_special::install();
    bela_simplify::install();
    bela_polys_factor::install();
    bela_polytools::install();
    bela_assumptions::install();
    crate::install();
}
