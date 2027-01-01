use super::*;

/// Integrands and right antiderivatives, most with a function that double
/// precision doesn't have everywhere.
const RIGHT: [(&str, &str); 9] = [
    ("sqrt(x**2)", "x*sqrt(x**2)/2"),
    ("a/(x*sqrt(x**2))", "-a/sqrt(x**2)"),
    ("log(1 - a*x)/x", "-polylog(2, a*x)"),
    ("exp(a*x)/x", "Ei(a*x)"),
    ("a*x**2/(1 - x)**2", "a*x**3*hyper((2, 3), (4,), x)/3"),
    (
        "(1 + a*x**2)**(1/3)*(1 + b*x**2)**(1/4)",
        "x*appellf1(1/2, -1/3, -1/4, 3/2, -a*x**2, -b*x**2)",
    ),
    ("polylog(2, a*x)/x + b", "polylog(3, a*x) + b*x"),
    ("sqrt(1 - a*sin(x)**2)", "elliptic_e(x, a)"),
    (
        "b*uppergamma(a, x)",
        "b*(x*uppergamma(a, x) - uppergamma(a + 1, x))",
    ),
];

/// 1 in one part of the line or of the parameters, and -1 in the other.
const FLIPS: [&str; 6] = [
    "sqrt(x**2)/x",
    "-sqrt(x**2)/x",
    "sqrt((x - 1)**2)/(x - 1)",
    "sqrt((x + 4)**2)/(x + 4)",
    "sqrt(a**2)/a",
    "-sqrt(a**2)/a",
];

/// The work of both passes: from nearly none to that of a real check.
const WORK: [(u64, u64); 5] = [
    (0, 0),
    (0, 100_000),
    (20_000, 100_000),
    (100_000, THOROUGH),
    (VALUES, THOROUGH),
];

/// An answer that is right in all parts but one is never accepted, however
/// little work the check may do; some right ones are, by the second pass too.
#[test]
fn wrong_in_one_region_is_never_accepted() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let x = c.symbol("x");
    let (mut wrong, mut right) = (0, [0; WORK.len()]);
    for (f, primitive) in RIGHT {
        let (f, primitive) = (parse(f), parse(primitive));
        let check = |e: &Expr, work| {
            confirmed(&c, &f, &x, e, DIRECTIONS, Some(work), 0.0) == Checked::Right
        };
        let usual = |(values, regions)| Work {
            values,
            regions,
            ..USUAL
        };
        for (count, work) in right.iter_mut().zip(WORK.map(usual)) {
            *count += usize::from(check(&primitive, work));
        }
        for flip in FLIPS {
            let flip = parse(flip);
            // A flip of a parameter that isn't there changes nothing.
            if !crate::has(&flip, &x) && !crate::has(&f, &c.symbol("a")) {
                continue;
            }
            let broken = c.mul_(vec![flip.clone(), primitive.clone()]);
            for work in [usual(WORK[1]), usual(WORK[2]), usual(WORK[4]), LONG] {
                assert!(!check(&broken, work), "{f}: {broken} with {work:?}");
                wrong += 1;
            }
        }
    }
    println!("{wrong} wrong answers refused, right ones accepted: {right:?}");
    assert!(right[4] >= 7 && right[3] >= 5, "{right:?}");
}

/// `log(x)` isn't real for `x < 0`, but its derivative is `1/x` there too.
#[test]
fn a_complex_constant_is_no_reason_to_refuse() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let f = bela_parsing::sympy::parse_expr(&c, "1/x").unwrap();
    let log = bela_parsing::sympy::parse_expr(&c, "log(2*x)").unwrap();
    assert!(antiderivative_by_rules(&c, &f, &x, &log));
}

/// Parameters of this function add up to -3 for one choice of their values, and
/// it has none there. That says nothing, but an answer without a value for any
/// negative parameter is not confirmed.
#[test]
fn a_choice_of_parameters_without_values_is_made_again() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let x = c.symbol("x");
    let f = parse("(e*x)**m*(f + g*x)*(b*x + c*x**2)**p");
    let answer = |factor: &str| {
        parse(&format!(
            "g*(e*x)**m*(b*x + c*x**2)**(p + 1)/(c*(m + 2*p + 2)) \
             + {factor}*x*(e*x)**m*(b*x + c*x**2)**p*(c*f*(m + 2*p + 2) - b*g*(m + p + 1)) \
             *hyper((-p, m + p + 1), (m + p + 2,), -c*x/b) \
             /(c*(1 + c*x/b)**p*(m + p + 1)*(m + 2*p + 2))"
        ))
    };
    assert!(antiderivative_by_rules(&c, &f, &x, &answer("1")));
    for wrong in ["(-1)", "sqrt(p**2)/p", "sqrt(b**2)/b", "(1 + 10**(-6))"] {
        assert!(
            !antiderivative_by_rules(&c, &f, &x, &answer(wrong)),
            "{wrong}"
        );
    }
    let nowhere = parse("Piecewise((b*x, b > 0), (nan, True))");
    assert!(!antiderivative_by_rules(&c, &parse("b"), &x, &nowhere));
}

/// Gigantic numbers are no good for exact powers: a product of two exponents has
/// a denominator of 101**2 at most, and no few of them add up to an integer.
#[test]
fn a_second_choice_has_small_numbers() {
    let c = Context::new();
    let s = c.symbol("s");
    for direction in 0..REAL_DIRECTIONS {
        let chosen: Vec<i64> = (0..6)
            .map(|i| {
                let first = as_exponent(&s, i, direction).unwrap();
                let (re, im, d) = chosen_again(first);
                assert_eq!((im, d, re.signum()), (0, 101, first.0.signum()));
                re
            })
            .collect();
        for (i, a) in chosen.iter().enumerate() {
            assert_ne!(a % 101, 0);
            for b in &chosen[i + 1..] {
                assert_ne!((a + b) % 101, 0, "{direction} {a} {b}");
            }
        }
    }
    assert_eq!(chosen_again((-3, 0, 1)), (-3, 0, 1));
    assert_eq!(chosen_again((21, 0, 7)), (304, 0, 101));
}

/// The size of the integrand makes no difference: a wrong derivative of 1e-12
/// is as wrong as one of 1.
#[test]
fn small_integrands_are_compared_by_their_size() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let x = c.symbol("x");
    for scale in ["10**(-12)", "10**(-40)", "10**30"] {
        for (f, right, wrong) in [
            ("x*exp(x)", "(x - 1)*exp(x)", "(x - 2)*exp(x)"),
            (
                "log(1 - x)/x",
                "-polylog(2, x)",
                "-polylog(2, x) + log(x)/1000",
            ),
            ("1/(x**2 + 1)", "atan(x)", "atan(x) + x/10**6"),
        ] {
            let [f, right, wrong] = [f, right, wrong].map(|e| parse(&format!("{scale}*({e})")));
            for check in [antiderivative, antiderivative_by_rules] {
                assert!(check(&c, &f, &x, &right), "{right} for {f}");
                assert!(!check(&c, &f, &x, &wrong), "{wrong} for {f}");
            }
        }
    }
}

/// For a negative discriminant `R**2`, the squares of the sines are real only
/// after their imaginary parts cancel. `evalf` finds that out.
const REAL_IN_THE_END: &str = "\
    (-sqrt(2)*sqrt(a*(d/x**2 + e)/(2*a*e - b*d - d*R))*sqrt(-a*(a/x**4 + b/x**2 + \
    c)/(-4*a*c + b**2))*R*sqrt(a + b*x**2 + \
    c*x**4)*elliptic_f(asin(sqrt(2)*sqrt((2*a/x**2 + b + R)/R)/2), -2*d*R/(2*a*e - \
    b*d - d*R))/(2*x*(a/x**4 + b/x**2 + c)) + x*(d/x**2 + e)*sqrt(a + b*x**2 + \
    c*x**4)/(2*e) - sqrt(2)*sqrt(-a*(a/x**4 + b/x**2 + c)/(-4*a*c + \
    b**2))*R*(d/x**2 + e)*sqrt(a + b*x**2 + \
    c*x**4)*elliptic_e(asin(sqrt(2)*sqrt((2*a/x**2 + b + R)/R)/2), -2*d*R/(2*a*e - \
    b*d - d*R))/(4*e*x*sqrt(a*(d/x**2 + e)/(2*a*e - b*d - d*R))*(a/x**4 + b/x**2 + \
    c)) + sqrt(2)*(b*e - c*d)*sqrt(d/x**2 + e)*sqrt(2*a*(d/x**2 + e)/(-2*a*e + \
    d*(b - R)) + 1)*sqrt(2*a*(d/x**2 + e)/(-2*a*e + d*(b + R)) + 1)*sqrt(a + \
    b*x**2 + c*x**4)*sqrt(2*a/x**2 + b - R)*sqrt(2*a/x**2 + b + \
    R)*elliptic_pi(-(-2*a*e + d*(b + R))/(2*a*e), asin(sqrt(2)*sqrt(-a/(-2*a*e + \
    d*(b + R)))*sqrt(d/x**2 + e)), (-2*a*e + d*(b + R))/(-2*a*e + d*(b - \
    R)))/(4*e**2*x*sqrt(-a/(-2*a*e + d*(b + R)))*sqrt(2*a*(d/x**2 + e)/d + (-2*a*e \
    + d*(b - R))/d)*sqrt(2*a*(d/x**2 + e)/d + (-2*a*e + d*(b + R))/d)*(a/x**4 + \
    b/x**2 + c)))/sqrt(d + e*x**2)";

#[test]
fn an_answer_that_jumps_by_rounding_is_refused() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let x = c.symbol("x");
    let f = parse("sqrt(a + b*x**2 + c*x**4)/sqrt(d + e*x**2)");
    let steady = parse(&REAL_IN_THE_END.replace('R', "sqrt(-4*a*c + b**2)"));
    assert!(antiderivative_by_rules(&c, &f, &x, &steady));
    // The factor of the sine is 2. If `evalf` doesn't find out that it is
    // real, the side of the cut is open, and the value can jump.
    let f = parse("2*I/(sqrt(1 - 4*x**2)*sqrt(1 - 4*x**2/30))");
    for (factor, right) in [("2", true), ("2*(cos(1) + I*sin(1))*exp(-I)", false)] {
        let primitive = parse(&format!("I*elliptic_f(asin({factor}*x), 1/30)"));
        assert_eq!(antiderivative_by_rules(&c, &f, &x, &primitive), right);
    }
    // A constant that isn't real is no jump.
    let log = parse("log(-3*x**2)/2");
    assert!(antiderivative_by_rules(&c, &parse("1/x"), &x, &log));
}

/// Its derivative has values of polylog(1, ..) with a small imaginary part.
#[test]
fn a_value_with_a_small_part_gets_more_precision() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let f = parse("atanh(a + b*f**(c + d*x))");
    let with = |sign: &str| {
        let answer = format!(
            "log(2*(-a/f**c + (U)/f**c)/(b*(-a/(b*f**c) + 1/(b*f**c))*(U + \
         1)))*atanh(U)/(d*log(f)) - log(2/(U + \
         1))*atanh(U)/(d*log(f)){sign}polylog(2, 1 - 2/(U + 1))/(2*d*log(f)) + \
         (a/f**c + f**(-c))*polylog(2, 1 - 2*(-a/f**c + (U)/f**c)/(b*(-a/(b*f**c) + \
         1/(b*f**c))*(U + 1)))/(b*d*(-2*a/(b*f**c) - 2/(b*f**c))*log(f))"
        );
        parse(&answer.replace('U', "(a + b*f**c*f**(d*x))"))
    };
    assert!(antiderivative_by_rules(&c, &f, &x, &with(" + ")));
    assert!(!antiderivative_by_rules(&c, &f, &x, &with(" - ")));
}

/// Right on both sides of the real line, and with the other sign on it.
#[test]
fn an_answer_that_is_wrong_on_a_cut_only() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    for (f, primitive, right) in [
        ("x/sqrt(-x**2 - 1)", "-sqrt(-x**2 - 1)", true),
        ("x/sqrt(-x**2 - 1)", "-1/sqrt(1/(-x**2 - 1))", false),
        (
            "sqrt(1 + 1/x)",
            "x*sqrt(1 + 1/x) + atanh(sqrt(1 + 1/x))",
            true,
        ),
        (
            "sqrt(1 + 1/x)",
            "sqrt(x)*sqrt(x + 1) + asinh(sqrt(x))",
            false,
        ),
    ] {
        let (f, primitive) = (parse(f), parse(primitive));
        assert_eq!(antiderivative_by_rules(&c, &f, &x, &primitive), right);
        assert_eq!(wrong_on_the_line(&c, &f, &x, &primitive), !right);
    }
}

fn antiderivative_by_rules(c: &Context, f: &Expr, x: &Expr, primitive: &Expr) -> bool {
    super::antiderivative_by_rules(c, f, x, primitive) == Checked::Right
}

/// The Appell function along its cut takes more work than one check may do. That
/// alone is no reason to refuse an answer, and none to take a wrong one.
#[test]
fn an_answer_that_takes_too_much_work_is_checked_for_longer() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let x = c.symbol("x");
    let f = parse("cot(e + f*x)**4/(a + a*sin(e + f*x))**(1/3)");
    let with = |factor: &str| {
        parse(&format!(
            "{factor}*(-a*sin(e + f*x) + a)*(a*sin(e + f*x) + a)**(8/3)\
             *appellf1(13/6, -3/2, 4, 19/6, (a*sin(e + f*x) + a)/(2*a), (a*sin(e + f*x) + a)/a)\
             /(13*a**4*f*sqrt(1 - (a*sin(e + f*x) + a)/(2*a))*cos(e + f*x))"
        ))
    };
    let right = with("12");
    assert_ne!(
        super::antiderivative_by_rules(&c, &f, &x, &right),
        Checked::Refused
    );
    assert!(antiderivative_by_long_check(&c, &f, &x, &right));
    assert_eq!(
        super::antiderivative_by_rules(&c, &f, &x, &with("-12")),
        Checked::Refused
    );
}

/// What stays unnoticed with one order of the sizes of positive parameters.
#[test]
fn positive_parameters_have_every_order() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let positive = |name: &str| {
        c.symbol_with(name, &[(crate::assume::Fact::Positive, true)])
            .unwrap()
    };
    let [p, q, r] = ["p", "q", "r"].map(positive);
    let plain = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let parse = |s: &str| {
        let known = [("p", &p), ("q", &q), ("r", &r)];
        let known = known.map(|(name, s)| (c.symbol(name), s.clone()));
        c.xreplace_one(&plain(s), &known.into_iter().collect())
    };
    let f = parse("p*q*r*cos(x)");
    assert!(antiderivative(&c, &f, &x, &parse("p*q*r*sin(x)")));
    for (a, b) in [
        ("p", "q"),
        ("q", "p"),
        ("q", "r"),
        ("r", "q"),
        ("p", "r"),
        ("r", "p"),
    ] {
        let flipped = parse(&format!("p*q*r*sin(x)*sqrt(({a} - {b})**2)/({a} - {b})"));
        assert!(!antiderivative(&c, &f, &x, &flipped), "{flipped}");
    }
}

/// An answer that is wrong, or has no value, between two singular points or
/// beyond all of them, where no fixed point of the check is.
#[test]
fn every_region_of_the_integrand_counts() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let flip = |a: i64| format!("sqrt((x - {a})**2)/(x - {a})");
    for (f, right, wrong) in [
        (
            "1/((x - 2)*(x - 5))",
            "(log(x - 5) - log(x - 2))/3",
            format!("(log(x - 5) - log(x - 2))/3*{}*{}", flip(2), flip(5)),
        ),
        (
            "1/(x - 20)",
            "log(x - 20)",
            format!("log(x - 20)*{}", flip(20)),
        ),
        (
            "1/(x + 20)",
            "log(x + 20)",
            format!("log(x + 20)*{}", flip(-20)),
        ),
        (
            "1/(x - 20)",
            "log(x - 20)",
            "Piecewise((log(x - 20), x < 20))".into(),
        ),
    ] {
        let [f, right, wrong] = [f, right, &wrong].map(parse);
        for check in [antiderivative, antiderivative_by_rules] {
            assert!(check(&c, &f, &x, &right), "{right}");
            assert!(!check(&c, &f, &x, &wrong), "{wrong}");
        }
    }
}

/// No value for one whole choice of the parameters.
#[test]
fn an_answer_without_values_for_negative_parameters_is_refused() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let f = parse("a*cos(x)");
    assert!(antiderivative(&c, &f, &x, &parse("a*sin(x)")));
    let partial = parse("Piecewise((a*sin(x), a > -1/2))");
    assert!(!antiderivative(&c, &f, &x, &partial));
}

/// A pole of the integrand in every part of a segment on a cut: the integral
/// over it has no value that the answer could contradict.
#[test]
fn poles_beside_a_cut_contradict_nothing() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    // The poles are in the first and the last part of a segment.
    for poles in ["(x - 253/112)*(x - 263/112)", "(x - 1/3)*(x - 5/2)"] {
        let e = parse(&format!("I*elliptic_f(asin(x), 1/4) + log(({poles})**2)"));
        let f = c.diff1(&e, &x).unwrap();
        assert!(antiderivative(&c, &f, &x, &e), "{poles}");
    }
}

/// The equations between complex parameters are decided by their values.
#[test]
fn cases_of_a_piecewise_are_decided_for_complex_parameters() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
    let f = parse("1/(a*sin(x) + b*cos(x))");
    let root = "sqrt(a**2 + b**2)";
    let answer = |sign: &str| {
        parse(&format!(
            "Piecewise((log(tan(x/2))/a, Eq(b, 0)), (-I/(b*cos(x) - I*b*sin(x)), Eq(a, -I*b)), \
             (I/(b*cos(x) + I*b*sin(x)), Eq(a, I*b)), \
             ({sign}(log(tan(x/2) - a/b + {root}/b) - log(tan(x/2) - a/b - {root}/b))/{root}, True))"
        ))
    };
    assert!(antiderivative(&c, &f, &x, &answer("")));
    assert!(!antiderivative(&c, &f, &x, &answer("-")));
}
