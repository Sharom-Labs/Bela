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

/// `RootSum(polynomial, Lambda(t, term))`, which the parser can't build here.
pub(crate) fn root_sum(
    c: &crate::expr::Context,
    polynomial: &str,
    term: &str,
) -> crate::expr::Expr {
    use bela_polytools::prelude::*;
    install_subsystems();
    let parse = |s: &str| bela_parsing::sympy::parse_expr(c, s).unwrap();
    let t = c.symbol("t");
    let polynomial = c
        .poly_new(&parse(polynomial), std::slice::from_ref(&t), None)
        .unwrap();
    c.rootsum_raw(&polynomial, &c.lambda1(&t, &parse(term)).unwrap())
}
