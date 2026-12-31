use super::*;
use proptest::prelude::*;

fn parse(c: &Context, text: &str) -> Expr {
    bela_parsing::sympy::parse_expr(c, text).unwrap()
}

struct System {
    eqs: Vec<Expr>,
    funcs: Vec<Expr>,
    x: Expr,
}

/// Equations separated by semicolons, with `Df` for the derivative of `f(x)`.
fn system(c: &Context, text: &str) -> System {
    crate::test_support::install_subsystems();
    let mut long = text.to_string();
    for f in ["f", "g", "h"] {
        long = long
            .replace(&format!("DD{f}"), &format!("Derivative({f}(x),x,x)"))
            .replace(&format!("D{f}"), &format!("Derivative({f}(x),x)"));
    }
    let funcs = ["f(x)", "g(x)", "h(x)"]
        .iter()
        .filter(|f| long.contains(**f));
    System {
        funcs: funcs.map(|f| parse(c, f)).collect(),
        eqs: long.split(';').map(|e| parse(c, e)).collect(),
        x: c.symbol("x"),
    }
}

impl System {
    fn solve(&self, c: &Context, ics: &[(Expr, Expr)]) -> Result<Vec<Vec<Expr>>> {
        dsolve_system(
            c,
            &self.eqs,
            Some(&self.funcs),
            Some(&self.x),
            ics,
            true,
            true,
        )
    }

    /// The number of constants of the only solution, which has to hold.
    fn constants(&self, c: &Context) -> usize {
        let solutions = self.solve(c, &[]).unwrap();
        assert_eq!(solutions.len(), 1);
        self.confirmed(c, &solutions[0])
    }

    fn confirmed(&self, c: &Context, solution: &[Expr]) -> usize {
        assert_eq!(
            holds(c, &self.eqs, solution, &self.x),
            Some(true),
            "{solution:?}"
        );
        let all = free(c, &tuple(c, solution.to_vec()));
        all.iter().filter(|s| sstr(s).starts_with('C')).count()
    }
}

#[test]
fn systems_with_equations_without_derivatives() {
    let c = Context::new();
    for (text, constants) in [
        ("Df - g(x); f(x) - g(x)", 1),
        ("Df - g(x); g(x) - x", 1),
        ("Df - f(x); g(x) - f(x) - 1", 1),
        ("Df - g(x); Df - f(x)", 1),
        ("Df - g(x); f(x) - x", 0),
        ("DDf - g(x); g(x) - f(x)", 2),
        ("Df - f(x) - Dg; f(x) + g(x)", 1),
        ("Df + Dg - f(x); Df + Dg - g(x)", 1),
        ("2*Df + 2*Dg - g(x) - x; Df + Dg - f(x)", 1),
        ("Df - f(x); g(x) - f(x)**2", 1),
        ("x*Df - g(x); g(x) - x*f(x) - h(x); h(x) - x**2", 1),
        ("Df - g(x); Dg - h(x); f(x) - x**3", 0),
    ] {
        assert_eq!(system(&c, text).constants(&c), constants, "{text}");
    }
}

#[test]
fn systems_without_one_solution() {
    let c = Context::new();
    // Contradictory, and that is proved.
    let none = system(&c, "Df + Dg - 1; Df + Dg - x");
    assert!(none.solve(&c, &[]).unwrap().is_empty());
    for text in [
        // Twice the same equation.
        "Df + Dg - f(x); 2*Df + 2*Dg - 2*f(x)",
        // Contradictory for some values of `a`.
        "Df + Dg - a; Df + Dg",
        "Df*Dg - f(x); Df*Dg - g(x)",
    ] {
        let found = system(&c, text).solve(&c, &[]);
        assert!(matches!(found, Err(Error::NotImplemented(_))), "{text}");
    }
}

#[test]
fn conditions_have_to_agree_with_the_equations() {
    let c = Context::new();
    let s = system(&c, "Df - g(x); g(x) - x");
    let at_zero = |f: i64, g: i64| {
        s.solve(
            &c,
            &[
                (parse(&c, "f(0)"), int(&c, f)),
                (parse(&c, "g(0)"), int(&c, g)),
            ],
        )
    };
    assert_eq!(s.confirmed(&c, &at_zero(1, 0).unwrap()[0]), 0);
    assert!(at_zero(1, 5).is_err());
    // No constants at all.
    let s = system(&c, "Df - g(x); f(x) - x");
    let start = |f: i64| s.solve(&c, &[(parse(&c, "f(0)"), int(&c, f))]);
    assert_eq!(s.confirmed(&c, &start(0).unwrap()[0]), 0);
    assert!(start(1).is_err());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(40))]

    /// `(A*D + B)*(f, g) = (p, q*x)`: as many constants as the degree of
    /// `det(A*s + B)`, and no answer where that is zero.
    #[test]
    fn constants_of_linear_systems(
        a in prop::array::uniform4(-1i64..=1),
        b in prop::array::uniform4(-2i64..=2),
        p in -1i64..=1,
        q in -1i64..=1,
    ) {
        let c = Context::new();
        let text = format!(
            "{}*Df + {}*Dg + {}*f(x) + {}*g(x) - {p}; {}*Df + {}*Dg + {}*f(x) + {}*g(x) - {q}*x",
            a[0], a[1], b[0], b[1], a[2], a[3], b[2], b[3],
        );
        let s = system(&c, &text);
        let both = c.tuple(&s.eqs).unwrap();
        prop_assume!(s.funcs.iter().all(|f| has(&both, f)) && !derivatives(&both).is_empty());
        let determinant = [
            b[0] * b[3] - b[1] * b[2],
            a[0] * b[3] + b[0] * a[3] - a[1] * b[2] - b[1] * a[2],
            a[0] * a[3] - a[1] * a[2],
        ];
        match determinant.iter().rposition(|d| *d != 0) {
            Some(degree) => prop_assert_eq!(s.constants(&c), degree, "{}", text),
            None => match s.solve(&c, &[]) {
                Ok(found) => prop_assert!(found.is_empty(), "{}", text),
                Err(e) => prop_assert!(matches!(e, Error::NotImplemented(_)), "{}", text),
            },
        }
    }
}
