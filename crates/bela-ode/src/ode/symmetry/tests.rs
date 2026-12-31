use super::*;

/// The solutions of an equation in the symbols `x, y, p`, which `solve` checks.
fn solved(text: &str) -> Vec<String> {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let y = c
        .apply(
            &crate::function::FunctionHead::undefined("f", &[]).unwrap(),
            std::slice::from_ref(&x),
        )
        .unwrap();
    let pairs = [
        (c.symbol("y"), y.clone()),
        (c.symbol("p"), diffn(&c, &y, &x, 1).unwrap()),
    ];
    let equation = bela_parsing::sympy::parse_expr(&c, text).unwrap();
    let equation = xreplace(&equation, &pairs).unwrap();
    let found = solve(&c, &equation, &y, &c.symbol("C1")).unwrap();
    found.iter().map(sstr).collect()
}

// The others need integrals, from a crate above this one: they are tested from
// Python, in `tests/py/solvers/ode/test_first_order_symmetries.py`.
#[test]
fn straight_lines_and_their_envelopes() {
    // The number of families, and that of envelopes.
    for (equation, lines, envelopes) in [
        ("p**2 - x*p + y", 1, 1),
        ("b**2 + 2*x*y*p + (a**2 - x**2)*p**2 - y**2", 2, 2),
        ("x*p - y + sqrt(p**2 + 1)", 1, 2),
        ("(x**2 - 1)*p - x*y + sqrt(x**2 + y**2 - 1)", 2, 2),
        ("p**5 - y*p + sin(x)", 0, 0),
    ] {
        let found = solved(equation);
        let with = found.iter().filter(|s| s.contains("C1")).count();
        assert_eq!((with, found.len() - with), (lines, envelopes), "{found:?}");
    }
}
