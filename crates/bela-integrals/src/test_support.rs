//! Test support: the subsystems this crate's unit tests reach through
//! kernel hooks (summation, assumptions, solvers, simplification, special
//! functions, stats, vector, the parser, polys), installed as the bindings
//! do. Integration tests call `bela_engine::install_all()` instead; unit
//! tests cannot, since bela-engine depends on this crate.

pub(crate) fn install_subsystems() {
    bela_evalf::install();
    bela_logic::install();
    bela_sets::install();
    bela_concrete::install();
    bela_series::install();
    bela_polys_factor::install();
    bela_polytools::install();
    bela_assumptions::install();
    bela_solvers::install();
    bela_simplify::install();
    bela_special::install();
    bela_stats::install();
    bela_vector::install();
    bela_parsing::sympy::install();
}
