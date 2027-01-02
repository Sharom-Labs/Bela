//! Piecewise integrals over a symbolic upper limit agree with the direct
//! numeric intervals (moved from the kernel's `integrals::piecewise` unit
//! tests: they call `integrate`, a by-name API method).
use bela_api::RootContext;
use bela_core::{Compound, Context, Expr, Func, Node};

fn install_integral_services() {
    bela_logic::install();
    bela_evalf::install();
    bela_sets::install();
    bela_special::install();
    bela_simplify::install();
    bela_series::install_asymptotic();
    bela_polys_factor::install();
    bela_polytools::install();
    bela_assumptions::install();
    bela_solvers::install();
    bela_integrals::install();
}

fn is_piecewise(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Piecewise, _))
}

#[test]
fn symbolic_partial_integral_matches_direct_numeric_intervals() {
    install_integral_services();
    let c = Context::new();
    let (x, z) = (c.symbol("x"), c.symbol("z"));
    let condition = c
        .relational(Compound::StrictLessThan, &x, &c.one())
        .unwrap();
    let integrand = c.piecewise(
        vec![(c.integer(2), condition), (c.nan(), c.boolean(true))],
        true,
    );
    let limit = c.tuple_(vec![x.clone(), c.zero(), z.clone()]);
    let formula = c.integrate(&integrand, &[limit]).unwrap();
    for n in -4..=8 {
        let endpoint = c.rational(n, 2).unwrap();
        let limit = c.tuple_(vec![x.clone(), c.zero(), endpoint.clone()]);
        let direct = c.integrate(&integrand, &[limit]).unwrap();
        let from_formula = c.subs_(&formula, &z, &endpoint).unwrap();
        let expected = if n <= 2 { c.integer(n) } else { c.nan() };
        assert_eq!(direct, expected, "numeric endpoint {n}/2");
        assert_eq!(from_formula, expected, "symbolic endpoint {n}/2");
    }
}

#[test]
fn nested_partial_integral_eliminates_collapsed_internal_gap_guards() {
    install_integral_services();
    let c = Context::new();
    let (x, z) = (c.symbol("x"), c.symbol("z"));
    let mut pairs = Vec::new();
    for i in 1..=3 {
        let coefficient = c.symbol(&format!("a{i}"));
        let condition = c
            .relational(Compound::StrictLessThan, &x, &c.integer(i))
            .unwrap();
        pairs.push((coefficient, condition));
    }
    let f = c.piecewise(pairs, true);
    let limit = c.tuple_(vec![x.clone(), c.zero(), z.clone()]);
    let first = c.integrate(&f, std::slice::from_ref(&limit)).unwrap();
    let product = c.mul_(vec![f, c.subs_(&first, &z, &x).unwrap()]);
    let second = c.integrate(&product, &[limit]).unwrap();
    let upper = c.func_(Func::Min, vec![c.integer(3), z.clone()]);
    let expected = c.relational(Compound::LessThan, &z, &upper).unwrap();
    assert!(is_piecewise(&second));
    assert_eq!(second.args()[1].args()[1], expected);
    // With coefficients 1, 2, 3, the accumulated first integral is 3 at
    // z=2 and 6 at the endpoint. Integrating F'F gives F²/2. Above the
    // endpoint the undefined tail must still be guarded.
    let mut specialized = second;
    for i in 1..=3 {
        specialized = c
            .subs_(&specialized, &c.symbol(&format!("a{i}")), &c.integer(i))
            .unwrap();
    }
    for (endpoint, value) in [
        (2, c.rational(9, 2).unwrap()),
        (3, c.integer(18)),
        (4, c.nan()),
    ] {
        assert_eq!(
            c.subs_(&specialized, &z, &c.integer(endpoint)).unwrap(),
            value
        );
    }
}
