use super::*;
use proptest::prelude::*;

/// The solutions of an equation in the symbols `x, y, p, q`, each checked.
fn solved(text: &str) -> Vec<String> {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let y = c
        .apply(
            &FunctionHead::undefined("f", &[]).unwrap(),
            std::slice::from_ref(&x),
        )
        .unwrap();
    let pairs = [
        (c.symbol("y"), y.clone()),
        (c.symbol("p"), diffn(&c, &y, &x, 1).unwrap()),
        (c.symbol("q"), diffn(&c, &y, &x, 2).unwrap()),
    ];
    let equation = bela_parsing::sympy::parse_expr(&c, text).unwrap();
    let equation = xreplace(&equation, &pairs).unwrap();
    let k = [c.symbol("C1"), c.symbol("C2")];
    let found = solve(&c, &equation, &y, &k, None).unwrap();
    let j = Jet::of(&c, &equation, &y).unwrap().unwrap();
    for s in &found {
        assert!(
            satisfies(&c, &j, &y, s).unwrap(),
            "{} is no solution of {text}",
            sstr(s)
        );
    }
    found.iter().map(sstr).collect()
}

fn has_both_constants(found: &[String]) -> bool {
    found.iter().any(|s| s.contains("C1") && s.contains("C2"))
}

// The integrals of the others need a crate above this one: they are tested from
// Python, in `tests/py/solvers/ode/test_nonlinear_reducible.py`.
#[test]
fn without_x_and_homogeneous() {
    for equation in ["y*q - p**2 - 1", "y*q - 2*p**2 - y**2"] {
        assert!(has_both_constants(&solved(equation)), "{equation}");
    }
}

#[test]
fn roots_of_squares_become_their_bases() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let parse = |text: &str| bela_parsing::sympy::parse_expr(&c, text).unwrap();
    for (text, smooth) in [
        ("sqrt(sinh(x + 1)**2)*coth(x + 1)", "cosh(x + 1)"),
        (
            "exp(C1*tan(x + C2)/sqrt(1/cos(x + C2)**2))",
            "exp(C1*sin(x + C2))",
        ),
        // No square, and one without such a function.
        ("sqrt(sin(x))", "sqrt(sin(x))"),
        ("sqrt(x**2)", "sqrt(x**2)"),
    ] {
        let found = without_jumps(&c, &parse(text), false).unwrap();
        assert_eq!(found, parse(smooth), "{}", sstr(&found));
    }
}

#[test]
fn leaves_the_others() {
    for equation in ["q + y", "q - sin(x*y)", "p - y**2 + x*sin(q)"] {
        assert!(solved(equation).is_empty(), "{equation}");
    }
}

#[test]
fn a_false_relation_is_found_out() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let y = unknown(&c, "f", &x).unwrap();
    let first = diffn(&c, &y, &x, 1).unwrap();
    let second = diffn(&c, &y, &x, 2).unwrap();
    // (y**2)'' = 0
    let equation = a2(&c, &m2(&c, &y, &second), &powi(&c, &first, 2));
    let j = Jet::of(&c, &equation, &y).unwrap().unwrap();
    let line = a2(&c, &x, &c.one());
    for (power, right) in [(2, true), (3, false)] {
        let relation = eq(&c, &powi(&c, &y, power), &line).unwrap();
        assert_eq!(satisfies(&c, &j, &y, &relation).unwrap(), right);
        let root = pow(&c, &line, &rat(&c, 1, power));
        let explicit = eq(&c, &y, &root).unwrap();
        assert_eq!(satisfies(&c, &j, &y, &explicit).unwrap(), right);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    #[test]
    fn homogeneous_equations(a in -4i64..5, b in -3i64..4, d in 1i64..4) {
        // y*y'' = b/d*y'**2 + a*y**2
        let equation = format!("{d}*y*q - ({b})*p**2 - ({a})*y**2");
        prop_assume!(b != 0);
        prop_assert!(has_both_constants(&solved(&equation)), "{}", equation);
    }
}
