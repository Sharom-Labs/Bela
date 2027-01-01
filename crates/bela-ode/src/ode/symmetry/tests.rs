use super::*;

/// An equation in the symbols `x, y, p`, and the function.
fn equation(c: &Context, text: &str) -> (Expr, Expr) {
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let y = c
        .apply(
            &crate::function::FunctionHead::undefined("f", &[]).unwrap(),
            std::slice::from_ref(&x),
        )
        .unwrap();
    let pairs = [
        (c.symbol("y"), y.clone()),
        (c.symbol("p"), diffn(c, &y, &x, 1).unwrap()),
    ];
    let equation = bela_parsing::sympy::parse_expr(c, text).unwrap();
    (xreplace(&equation, &pairs).unwrap(), y)
}

/// Its solutions, which `solve` checks.
fn solved(text: &str) -> Vec<String> {
    let c = Context::new();
    let (equation, y) = equation(&c, text);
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
        ("x*p - y + sqrt(p**2 + 1)", 1, 1),
        ("y - x*p + sqrt(p**2 - 1)", 1, 1),
        ("(x**2 - 1)*p - x*y + sqrt(x**2 + y**2 - 1)", 2, 2),
        ("p**5 - y*p + sin(x)", 0, 0),
    ] {
        let found = solved(equation);
        let with = found.iter().filter(|s| s.contains("C1")).count();
        assert_eq!((with, found.len() - with), (lines, envelopes), "{found:?}");
    }
}

#[test]
fn initial_conditions_of_an_equation_with_a_root() {
    use crate::ode::dsolve::{DsolveOut, OdeOpts, dsolve};
    let c = Context::new();
    let solve = |text: &str, start: i64| {
        let (equation, y) = equation(&c, text);
        let at = subs(&c, &y, &c.symbol("x"), &c.zero()).unwrap();
        let opts = OdeOpts {
            ics: vec![(at, int(&c, start))],
            n: Some(6),
            ..OdeOpts::default()
        };
        match dsolve(&c, &equation, Some(&y), true, &opts) {
            Ok(DsolveOut::Sols(found)) if !found.is_empty() => {
                found.iter().map(|s| sstr(&rhs(s))).collect()
            }
            Ok(_) => panic!("no solution: {text}, {start}"),
            _ => vec![],
        }
    };
    let (up, down) = ("y - x*p - sqrt(1 + p**2)", "y - x*p + sqrt(1 + p**2)");
    for (text, start, expected) in [
        // -sqrt(1 - x**2) has the sign of the other equation.
        (up, -1, vec![]),
        (up, 1, vec!["1", "sqrt(1 - x**2)"]),
        (up, 2, vec!["-sqrt(3)*x + 2", "sqrt(3)*x + 2"]),
        (down, 1, vec![]),
        (down, -1, vec!["-1", "-sqrt(1 - x**2)"]),
    ] {
        let mut found: Vec<String> = solve(text, start);
        found.sort();
        assert_eq!(found, expected, "{text}, {start}");
    }
}

#[test]
fn families_with_the_sign_of_another_equation() {
    let c = Context::new();
    let (x, k) = (c.symbol("x"), c.symbol("C1"));
    let wave = c.func(crate::expr::Func::Cosh, &[a2(&c, &x, &k)]).unwrap();
    let half = sqrt(&c, &m2(&c, &x, &sub(&c, &k, &x)));
    for (text, upper, kept) in [
        ("y - sqrt(1 + p**2)", &wave, vec![1]),
        ("y + sqrt(1 + p**2)", &wave, vec![-1]),
        // The lower half circles are right for negative `C1`.
        ("y - x*p - x*sqrt(1 + p**2)", &half, vec![1, -1]),
    ] {
        let (equation, y) = equation(&c, text);
        let signed = |s: i64| eq(&c, &y, &m2(&c, &int(&c, s), upper)).unwrap();
        let both = vec![signed(1), signed(-1)];
        let found = crate::ode::branches::holding(&c, &equation, &y, both);
        let right: Vec<Expr> = kept.into_iter().map(signed).collect();
        assert_eq!(found, right, "{text}");
    }
}

#[test]
fn several_lines_through_a_point() {
    use crate::ode::dsolve::{DsolveOut, OdeOpts, dsolve};
    let c = Context::new();
    for (text, start, slopes) in [
        ("y - x*p - sqrt(4 + p**2)", int(&c, 3), "5"),
        ("y - x*p - sqrt(1 - p**2)", rat(&c, 1, 2), "3/4"),
    ] {
        let (equation, y) = equation(&c, text);
        let x = c.symbol("x");
        let at = subs(&c, &y, &x, &c.zero()).unwrap();
        let opts = OdeOpts {
            ics: vec![(at, start.clone())],
            n: Some(6),
            ..OdeOpts::default()
        };
        let Ok(DsolveOut::Sols(found)) = dsolve(&c, &equation, Some(&y), true, &opts) else {
            panic!("{text}");
        };
        assert_eq!(found.len(), 2, "{text}: {found:?}");
        for s in &found {
            let slope = diff(&c, &rhs(s), &x).unwrap();
            assert_eq!(sstr(&powi(&c, &slope, 2)), slopes, "{text}: {found:?}");
            assert_eq!(subs(&c, &rhs(s), &x, &c.zero()).unwrap(), start);
        }
        assert_ne!(found[0], found[1]);
    }
}

#[test]
fn no_half_of_a_solution() {
    let c = Context::new();
    let (equation, y) = equation(&c, "p - sqrt(y + x**2)");
    let parse = |e: &str| bela_parsing::sympy::parse_expr(&c, e).unwrap();
    // The first is right for x < 0 only, and the second for x > 0.
    for e in ["x**2*(1 - sqrt(17))/8", "x**2*(1 + sqrt(17))/8"] {
        let s = eq(&c, &y, &parse(e)).unwrap();
        let found = crate::ode::branches::holding(&c, &equation, &y, vec![s]);
        assert!(found.is_empty(), "{e}");
    }
}

#[test]
fn a_branch_that_is_right_far_from_the_condition() {
    use crate::ode::dsolve::{DsolveOut, OdeOpts, dsolve};
    let c = Context::new();
    let (equation, y) = equation(&c, "sqrt(p) - y");
    let at = subs(&c, &y, &c.symbol("x"), &c.zero()).unwrap();
    let opts = OdeOpts {
        ics: vec![(at, int(&c, -1))],
        n: Some(6),
        ..OdeOpts::default()
    };
    // -1/(x + 1) solves it for x < -1 only.
    let found = dsolve(&c, &equation, Some(&y), true, &opts);
    let found: Option<Vec<Expr>> = match found {
        Ok(DsolveOut::Sols(found)) => Some(found),
        _ => None,
    };
    // An empty list would say that there is no solution at all.
    assert_eq!(found, None);
}

#[test]
fn the_envelope_has_the_sign_of_the_equation() {
    use crate::ode::dsolve::dsolve_default;
    let c = Context::new();
    let (equation, y) = equation(&c, "y - x*p - sqrt(p**2 - 1)");
    let found = dsolve_default(&c, &equation, &y).unwrap();
    let found: Vec<String> = found.iter().map(|s| sstr(&rhs(s))).collect();
    assert_eq!(found, ["C1*x + sqrt(C1**2 - 1)", "-sqrt(x**2 - 1)"]);
}
