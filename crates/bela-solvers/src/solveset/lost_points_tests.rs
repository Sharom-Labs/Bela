//! Single points that a method of solution passes over or adds by mistake.
use super::*;
#[allow(unused_imports)]
use bela_sets::prelude::*;

fn parse(c: &Context, source: &str) -> Expr {
    bela_parsing::sympy::parse_expr(c, source).unwrap_or_else(|_| panic!("{source} can't be read"))
}

/// The interval between two integers, or the real line.
type Domain = Option<(i64, i64)>;

fn set(c: &Context, domain: Domain) -> Expr {
    match domain {
        Some((a, b)) => c.interval(&c.int(a), &c.int(b), false, false).unwrap(),
        None => c.reals(),
    }
}

/// Solves `source` over `domain`, and checks some points.
fn check(source: &str, domain: Domain, inside: &[&str], outside: &[&str]) {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let domain = set(&c, domain);
    let mut f = parse(&c, source);
    if !matches!(f.node(), Node::Compound(..)) {
        f = c.expand(&f).unwrap();
    }
    let solutions = c.solveset(&f, &c.symbol("x"), &domain).unwrap();
    for (points, expected) in [(inside, true), (outside, false)] {
        for point in points {
            assert_eq!(
                c.set_in(&solutions, &parse(&c, point)).ok(),
                Some(expected),
                "{point} in {solutions}, for {source}"
            );
        }
    }
}

#[test]
fn both_ends_of_the_half_angle_tangent() {
    check(
        "cos(x)**5 + sin(x)**3 + 1",
        None,
        &["pi", "3*pi/2", "-pi"],
        &["0", "pi/2"],
    );
}

// sin(x)**5 - sin(x) - 3 is at most -2 for real x.

#[test]
fn a_solution_at_the_pole_of_the_half_angle_tangent() {
    for domain in [None, Some((0, 10))] {
        check(
            "(1 + cos(x))*(sin(x)**5 - sin(x) - 3)",
            domain,
            &["pi", "3*pi"],
            &["0", "pi/2"],
        );
    }
    check(
        "sin(2*x)*(sin(x)**5 - sin(x) - 3)",
        None,
        &["0", "pi/2", "pi", "3*pi/2"],
        &["pi/3", "pi/4"],
    );
    check(
        "sin(4*x)*(sin(x)**5 - sin(x) - 3)",
        None,
        &["0", "pi/4", "pi/2", "3*pi/4", "pi", "3*pi/2"],
        &["pi/3"],
    );
    check(
        "(1 + cos(3*x))*(sin(x)**5 - sin(x) - 3)",
        None,
        &["pi/3", "pi", "5*pi/3"],
        &["0"],
    );
}

#[test]
fn an_undefined_point_stays_out() {
    // The product with the cotangent tends to zero at pi/2, but not at pi.
    check(
        "sin(x)*(sin(x)**5 - sin(x) - 3)*cot(x)",
        None,
        &["pi/2"],
        &["pi", "0"],
    );
}

#[test]
fn values_of_a_cosine_outside_the_domain_of_the_symbol() {
    check(
        "2*cos(x)**2 - cos(x) - 1",
        Some((0, 10)),
        &["0", "2*pi/3", "4*pi/3", "2*pi"],
        &["pi"],
    );
    check(
        "tan(x)**2 - 4*tan(x) - 5",
        Some((1, 7)),
        &["3*pi/4", "atan(5)", "pi + atan(5)"],
        &["pi/4", "2"],
    );
}

#[test]
fn a_pole_solves_no_inequality_that_holds_elsewhere() {
    for domain in [None, Some((0, 10))] {
        check(
            "tan(x)**2 >= 0",
            domain,
            &["pi", "pi/4"],
            &["pi/2", "3*pi/2"],
        );
        check("tan(x)**4 > -1", domain, &["pi", "pi/4"], &["pi/2"]);
        check("cot(x)**2 >= 0", domain, &["pi/2", "pi/4"], &["pi", "0"]);
        check("x**2 >= 0", domain, &["0", "1"], &[]);
    }
}

#[test]
fn a_root_times_zero_is_zero() {
    for (source, inside, outside) in [
        (
            "sqrt(x**2*(x - 1)) >= 0",
            &["0", "1", "2"][..],
            &["1/2", "-1"][..],
        ),
        ("sqrt(x**2*(x - 1)) > 0", &["2"], &["0", "1", "1/2"]),
        ("sqrt(x)*sqrt(x - 1) >= 0", &["0", "1", "2"], &["1/2", "-1"]),
        ("x*sqrt(x - 1) >= 0", &["0", "1", "2"], &["1/2", "-1"]),
        ("x*sqrt(x - 1) + 1 > 0", &["0", "1", "2"], &["1/2", "-1"]),
        (
            "x*(x + 1)*sqrt(x - 1) <= 0",
            &["0", "1", "-1"],
            &["1/2", "2"],
        ),
        ("sqrt(x - 1) >= 0", &["1", "2"], &["0"]),
    ] {
        check(source, None, inside, outside);
    }
}

#[test]
fn a_constant_that_is_zero_in_another_form() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let solve = |source: &str| {
        c.solveset(&parse(&c, source), &c.symbol("x"), &c.reals())
            .unwrap()
    };
    for zero in ["log(6) - log(2) - log(3)", "sin(1)**2 + cos(1)**2 - 1"] {
        assert_eq!(solve(zero), c.reals());
        assert_eq!(solve(&format!("({zero})*(x - 1)")), c.reals());
    }
    assert_eq!(solve("log(6) - log(2) - 1"), c.empty_set());
    let one = c.finite_set(vec![c.one()], true).unwrap();
    assert_eq!(solve("(log(6) - log(2) - 1)*(x - 1)"), one);
}

#[test]
fn imaginary_parts_that_cancel() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let contains = |domain: Domain, number: &str| {
        let result = c
            .set_contains(&set(&c, domain), &parse(&c, number))
            .unwrap();
        bela_sets::fuzzy_bool(&result)
    };
    let one = "(-1)**(1/3) + (-1)**(-1/3)";
    assert_eq!(contains(Some((0, 2)), one), Some(true));
    assert_eq!(contains(Some((2, 3)), one), Some(false));
    assert_eq!(contains(None, one), Some(true));
    assert_eq!(contains(None, "(-1)**(1/3)"), Some(false));
}

/// The root that an equation is solved for isn't in the domain of the symbol,
/// and isn't real where the symbol is negative.
#[test]
fn a_root_outside_the_domain_of_the_symbol() {
    let eight = "x**2 + x**(1/3) + 1/x**(1/3) - 133/2";
    check(eight, Some((5, 10)), &["8"], &["6"]);
    check(eight, Some((9, 10)), &[], &["8", "9"]);
    check("sqrt(x + 1) + x**(1/3) - 5", Some((5, 10)), &["8"], &["6"]);
    let negative = "x**(2/3) - 2*x**(1/3) + 4";
    check(negative, None, &["-8"], &["8", "0"]);
    check(negative, Some((-10, -5)), &["-8"], &["-9"]);
    check(negative, Some((0, 10)), &[], &["8"]);
}

/// With a parameter `p`, `-p**3` solves the equation for positive `p`. The
/// condition on it can stay open, but must not exclude it.
#[test]
fn a_root_that_is_not_real_with_a_parameter() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let f = parse(&c, "x**(2/3) - p*x**(1/3) + p**2");
    let solutions = c.solveset(&f, &c.symbol("x"), &c.reals()).unwrap();
    let at_two = c.subs(&solutions, &c.symbol("p"), &c.int(2)).unwrap();
    let member = c.set_contains(&at_two, &c.int(-8)).unwrap();
    assert!(
        !crate::ode_helpers::is_false(&member),
        "{solutions}: {member}"
    );
}
