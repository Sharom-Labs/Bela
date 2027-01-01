use super::*;
use proptest::prelude::*;

fn setup() -> (Context, Expr) {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    (c, x)
}

fn parse(c: &Context, text: &str) -> Expr {
    bela_parsing::sympy::parse_expr(c, text).unwrap()
}

/// The answer for `z'' = r*z`.
fn normal(c: &Context, x: &Expr, r: &Expr) -> Answer {
    solve(c, x, &[neg(c, r), c.zero(), c.one()], &c.zero()).unwrap()
}

fn independent(c: &Context, x: &Expr, [a, b]: &[Expr; 2]) -> bool {
    let w = sub(
        c,
        &m2(c, a, &diff(c, b, x).unwrap()),
        &m2(c, b, &diff(c, a, x).unwrap()),
    );
    // A second solution may have an integral.
    has_integral(&w)
        || [(3, 10), (7, 5), (23, 10)].iter().any(|(p, q)| {
            let mut at = vec![];
            sample_values(c, x, [&w], &mut at);
            at.push((x.clone(), rat(c, *p, *q)));
            numeric(c, &w, &at).is_some_and(|w| w.norm() > 1e-9)
        })
}

fn solved(c: &Context, x: &Expr, r: &Expr) -> [Expr; 2] {
    match normal(c, x, r) {
        Answer::Solved(values, _) => {
            assert!(independent(c, x, &values), "{values:?}");
            values
        }
        Answer::NoneExists => panic!("no solution for {}", sstr(r)),
        Answer::Open => panic!("not decided for {}", sstr(r)),
    }
}

/// `z'' = r*z` with the differences `a, b, d` of the exponents at 0, 1 and
/// infinity.
fn triangle(c: &Context, x: &Expr, a: (i64, i64), b: (i64, i64), d: (i64, i64)) -> Expr {
    let square = |v: (i64, i64)| rat(c, v.0 * v.0, v.1 * v.1);
    let one = c.one();
    let y = sub(c, x, &one);
    let quarter = rat(c, 1, 4);
    let middle = add(
        c,
        vec![
            square(d),
            one.clone(),
            neg(c, &square(a)),
            neg(c, &square(b)),
        ],
    );
    m2(
        c,
        &quarter,
        &add(
            c,
            vec![
                div(c, &sub(c, &square(a), &one), &powi(c, x, 2)),
                div(c, &sub(c, &square(b), &one), &powi(c, &y, 2)),
                div(c, &middle, &m2(c, x, &y)),
            ],
        ),
    )
}

#[test]
fn proves_that_nothing_exists() {
    let (c, x) = setup();
    for r in [
        "x",
        "x**2 + 2",
        "x**3 + 1",
        "1 - 15/(16*x**2)",
        "1/x + 1/x**2",
    ] {
        let r = parse(&c, r);
        assert!(matches!(normal(&c, &x, &r), Answer::NoneExists), "{r:?}");
    }
    let r = triangle(&c, &x, (1, 2), (1, 3), (1, 7));
    assert!(matches!(normal(&c, &x, &r), Answer::NoneExists));
}

#[test]
fn solves_the_examples_of_the_papers() {
    let (c, x) = setup();
    for r in [
        // Kovacic 1986, 3.2, example 1 and 4.2.
        "(4*x**6 - 8*x**5 + 12*x**4 + 4*x**3 + 7*x**2 - 20*x + 4)/(4*x**4)",
        "1/x - 3/(16*x**2)",
        // Bessel's equation of the order 5/2.
        "6/x**2 - 1",
        "x**2 + 3",
    ] {
        solved(&c, &x, &parse(&c, r));
    }
}

#[test]
fn finds_conjugate_exponentials() {
    let (c, x) = setup();
    for r in ["2", "-1/3", "1/x**2", "-1/x**4"] {
        solved(&c, &x, &parse(&c, r));
    }
}

#[test]
fn keeps_parameters() {
    let (c, x) = setup();
    for r in ["a**2", "a", "(n**2 - 1/4)/x**2", "a**2*x**2 + a"] {
        solved(&c, &x, &parse(&c, r));
    }
}

#[test]
fn solves_with_finite_groups() {
    let (c, x) = setup();
    for last in [3, 4, 5] {
        solved(&c, &x, &triangle(&c, &x, (1, 2), (1, 3), (1, last)));
    }
}

#[test]
fn adds_a_particular_solution() {
    let (c, x) = setup();
    // (x**2 + 1)*y'' - 2*x*y' + 2*y = 6*(x**2 + 1)**2
    let a = [parse(&c, "2"), parse(&c, "-2*x"), parse(&c, "x**2 + 1")];
    let forcing = parse(&c, "6*(x**2 + 1)**2");
    assert!(matches!(
        solve(&c, &x, &a, &forcing).unwrap(),
        Answer::Solved(_, Some(_))
    ));
}

/// `sqrt(x**2 + 1)*sqrt(x)*z = exp(+-(x**2 + 1)**2/8)`, almost zero far away.
#[test]
fn a_solution_below_the_smallest_float() {
    let (c, x) = setup();
    let r = parse(
        &c,
        "x**2*(x**2 + 1)**2/4 + 2*x**2/(x**2 + 1)**2 + (2*x/(x**2 + 1) + 1/x)**2/4 \
         - 1/(x**2 + 1) + 1/(2*x**2)",
    );
    solved(&c, &x, &r);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// `z = x**(a/2)*(x - 1)**(b/3)*exp(s*x + t/x)*(x + k)`.
    #[test]
    fn finds_random_exponentials(a in -5i64..6, b in -4i64..5, s in -2i64..3, t in -1i64..2, k in 1i64..5) {
        let (c, x) = setup();
        let w = add(&c, vec![
            div(&c, &rat(&c, a, 2), &x),
            div(&c, &rat(&c, b, 3), &sub(&c, &x, &c.one())),
            int(&c, s),
            neg(&c, &div(&c, &int(&c, t), &powi(&c, &x, 2))),
            powi(&c, &a2(&c, &x, &int(&c, k)), -1),
        ]);
        let r = a2(&c, &diff(&c, &w, &x).unwrap(), &powi(&c, &w, 2));
        solved(&c, &x, &r);
    }

    /// `z'/z = (m*x + k)/(x**2 + 2*b*x + b**2 + d) + a/x + s`: exponents that
    /// are conjugate at conjugate poles.
    #[test]
    fn finds_conjugate_poles(m in -3i64..4, k in 1i64..5, b in -1i64..2, d in 1i64..4, a in -2i64..3, s in -1i64..2) {
        let (c, x) = setup();
        let below = a2(&c, &powi(&c, &a2(&c, &x, &int(&c, b)), 2), &int(&c, d));
        let above = a2(&c, &m2(&c, &int(&c, m), &x), &int(&c, k));
        let w = add(&c, vec![div(&c, &above, &below), div(&c, &int(&c, a), &x), int(&c, s)]);
        let r = a2(&c, &diff(&c, &w, &x).unwrap(), &powi(&c, &w, 2));
        solved(&c, &x, &r);
    }

    /// `z1*z2 = sqrt(x)**a*(x**2 + k)**b` with the Wronskian's square `w`.
    #[test]
    fn finds_random_products(a in -3i64..4, b in -1i64..2, k in 1i64..4, w in 1i64..6, negative: bool) {
        let (c, x) = setup();
        let base = a2(&c, &powi(&c, &x, 2), &int(&c, k));
        let v = a2(&c, &div(&c, &rat(&c, a, 2), &x), &div(&c, &m2(&c, &int(&c, 2 * b), &x), &base));
        let square = m2(&c, &powi(&c, &x, a), &powi(&c, &base, 2 * b));
        let w = int(&c, if negative { -w } else { w });
        let r = add(&c, vec![
            m2(&c, &rat(&c, 1, 2), &diff(&c, &v, &x).unwrap()),
            m2(&c, &rat(&c, 1, 4), &powi(&c, &v, 2)),
            div(&c, &w, &m2(&c, &int(&c, 4), &square)),
        ]);
        solved(&c, &x, &r);
    }
}

// That `dsolve` goes on to the power series then needs crates above this one: it
// is tested from Python, in `tests/py/solvers/ode/test_kovacic.py`.
#[test]
fn a_closed_form_without_a_value_contradicts_no_condition() {
    use crate::ode::dsolve::solve_ics;
    let (c, x) = setup();
    let y = parse(&c, "f(x)");
    let slope = subs(&c, &diff(&c, &y, &x).unwrap(), &x, &c.zero()).unwrap();
    let ics = [(parse(&c, "f(0)"), c.one()), (slope, int(&c, 2))];
    let constants = [c.symbol("C1"), c.symbol("C2")];
    let fitted = |closed: &str| {
        let closed = eq(&c, &y, &parse(&c, closed)).unwrap();
        solve_ics(&c, &[closed], std::slice::from_ref(&y), &constants, &ics)
    };
    for closed in [
        "(C1 + C2*lowergamma(1/3, x**3/3))*exp(x**3/3)",
        "(C1 + C2*uppergamma(1/4, x**4/2))*exp(x**4/4)",
        "C1*x + C2*(sqrt(2)*(x**4)**(1/4)*uppergamma(3/4, x**4/4)/2 - exp(-x**4/4))",
    ] {
        let fitted = fitted(closed);
        assert!(
            matches!(fitted, Err(bela_core::Error::NotImplemented(_))),
            "{closed}: {fitted:?}"
        );
    }
    let fitted = fitted("C1*x + C2*x**2");
    assert!(
        matches!(fitted, Err(bela_core::Error::InvalidArgument(_))),
        "{fitted:?}"
    );
}

#[test]
fn factors_of_equations_of_higher_order() {
    let (c, x) = setup();
    let y = parse(&c, "y(x)");
    let k: Vec<Expr> = (1..5).map(|n| c.symbol(&format!("C{n}"))).collect();
    let solved = |text: &str, order: usize| {
        let mut equation = parse(&c, text);
        for n in (0..=order).rev() {
            let name = c.symbol(&format!("y{n}"));
            equation = subs(&c, &equation, &name, &diffn(&c, &y, &x, n).unwrap()).unwrap();
        }
        higher::solve(&c, &equation, &y, order, &k).unwrap()
    };
    // From the collection of N. M. Abbasi, https://www.12000.org.
    for (text, order) in [
        // y = x is a solution (14216).
        ("x*y3 - y2 - x*y1 + y0 + x**2 - 1", 3),
        // Two polynomials (14869).
        (
            "x**3*y3 - x**2*(x + 3)*y2 + 2*x*(x + 3)*y1 - (2*x + 6)*y0",
            3,
        ),
        // (12783)
        ("x**2*(x + 3)*y3 - 3*x*(x + 2)*y2 + (6*x + 6)*y1 - 6*y0", 3),
        // ((x**2 + 2)*D - 2*x)*(D**2 + 1) (6697).
        ("(x**2 + 2)*y3 - 2*x*y2 + (x**2 + 2)*y1 - 2*x*y0", 3),
        // (D*x)*(D**2 + 1), with no right factor.
        ("x*y3 + y2 + x*y1 + y0", 3),
        // Exact (14233).
        ("(x**3 + 1)*y3 + 9*x**2*y2 + 18*x*y1 + 6*y0", 3),
        ("x**2*y4 + 8*x*y3 + 12*y2", 4),
    ] {
        let found = solved(text, order).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(lhs(&found), y);
        let value = rhs(&found);
        assert!(k[..order].iter().all(|k| has_free(&c, &value, k)), "{text}");
    }
    // Products of two Airy functions, and a hypergeometric series.
    for text in ["y3 + 2*x*y1 + y0", "y3 + x*y0"] {
        assert!(solved(text, 3).is_none(), "{text}");
    }
}
