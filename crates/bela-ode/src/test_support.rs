//! Test support: the subsystems this crate's unit tests reach through
//! kernel hooks, installed in `bela_engine::install_all()`'s order (these
//! tests ran as kernel unit tests, which installed every in-kernel subsystem
//! with each context). Unit tests cannot use `bela_engine::install_all()`:
//! the engine depends on this crate.

pub(crate) fn install_subsystems() {
    bela_evalf::install();
    bela_logic::install();
    bela_sets::install();
    bela_special::install();
    bela_simplify::install();
    bela_concrete::install();
    bela_polys_factor::install();
    bela_polytools::install();
    bela_stats::install();
    bela_vector::install();
    bela_parsing::sympy::install();
    bela_assumptions::install();
    bela_solvers::install();
    crate::install();
}
