//! Tests of the rules that extend Rubi.
use bela_core::{Context, Expr};

use crate::Rubi;

fn parse(c: &Context, text: &str) -> Expr {
    bela_parsing::sympy::parse_expr(c, text).unwrap()
}

/// `integrate(f, x)`, where the derivative of an answer has been checked.
fn integrated(c: &Context, f: &str) -> String {
    crate::integrator::install();
    bela_engine::install_all();
    let answer = bela_integrals::integrate(c, &parse(c, f), &[c.symbol("x")]);
    answer.unwrap().to_string()
}

#[test]
fn every_rule_is_understood() {
    bela_engine::install_all();
    let c = Context::new();
    let extension = Rubi::extension(&c).unwrap().unwrap();
    assert_eq!(extension.skipped, []);
    let named = |line: &&str| line.starts_with("(* rule ");
    let rules = crate::EXTENSION.lines().filter(named).count();
    assert!(rules >= 384 && extension.rules.len() >= rules);
}

/// One integral for each kind of rule; the last one takes an exponent that
/// depends on `x`.
#[test]
fn integrals_that_need_more_than_rubi() {
    let c = Context::new();
    for (f, function) in [
        (
            "sqrt(a + x**2)*sqrt(b - x**2)/(k + x**2)**(3/2)",
            "elliptic_e",
        ),
        ("1/sqrt(3 + k*sqrt(4 + x**2))", "elliptic_f"),
        ("csc(x)*csc(x + a)**2", "atanh"),
        ("k**x*sqrt(2*sin(x))*sqrt(5*cot(x))", "hyper"),
    ] {
        let found = integrated(&c, f);
        assert!(found.contains(function), "{f}: {found}");
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// All partial fractions at once, with sums of products in the coefficients.
#[test]
fn poles_of_sines_and_cosines_with_different_shifts() {
    let c = Context::new();
    for f in [
        "csc(x)**2*csc(x + a)**2",
        "sec(x)**3*sec(x + a)",
        "csc(x)**2*sec(x + a)",
    ] {
        let found = integrated(&c, f);
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// `(1 - 3*x)**(-2)/x` has partial fractions, and a root of `1 - 3*x` beside it
/// must not hide them.
#[test]
fn a_rational_factor_is_expanded_by_itself() {
    let c = Context::new();
    for f in [
        "1/(x*(1 - 3*x)**(3/2)*sqrt(1 + x + 2*x**2))",
        "1/(x*(1 - 3*x)**(5/2)*sqrt(1 + x + 2*x**2))",
    ] {
        let found = integrated(&c, f);
        assert!(found.contains("elliptic_pi"), "{f}: {found}");
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// `1/(d + e*x**2)` as a sum over `d**2 - e**2*x**4` stays one.
#[test]
fn a_power_of_a_quartic_beside_a_quadratic() {
    let c = Context::new();
    for f in [
        "x**m/((d + e*x**2)*sqrt(a + c*x**4))",
        "(a + c*x**4)**p/(d + e*x**2)**3",
    ] {
        let found = integrated(&c, f);
        assert!(found.contains("appellf1"), "{f}: {found}");
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// Where the sign of a quotient shows only after its root is taken together: the
/// other form is wrong on both sides of the zero of `1 - sqrt(c/a)*x**2`.
#[test]
fn a_root_of_a_quartic_over_a_square() {
    let c = Context::new();
    for f in [
        "sqrt(a + c*x**4)/(d + e*x**2)**2",
        "sqrt(a + b*x**2 + c*x**4)/(d + e*x**2)**2",
    ] {
        let found = integrated(&c, f);
        assert!(found.contains("elliptic_pi"), "{f}: {found}");
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// Right answers whose check needs values of special functions with arguments on
/// a cut, close to a singular point, or in a form whose parts cancel. From the
/// tests of integration by Nasser M. Abbasi, 12000.org.
#[test]
fn answers_with_arguments_that_are_hard_to_evaluate() {
    let c = Context::new();
    for (f, function) in [
        (
            "(e + f*x)**p*(g + h*x)**q/((a + b*x)*(c + d*x))",
            "appellf1",
        ),
        ("(A + B*sin(x)**2)*(a + b*sin(x)**2)**p", "appellf1"),
        (
            "(d*sin(x))**n*(A + B*sin(x) + C*sin(x)**2)/(a + b*sin(x))",
            "appellf1",
        ),
        ("sqrt(a + c*x**2)/((d + e*x)*sqrt(f + g*x))", "elliptic_pi"),
        (
            "(a - c*x**4)**(3/2)/(x**4*(d + e*x**2)**(3/2))",
            "elliptic_pi",
        ),
    ] {
        let found = integrated(&c, f);
        assert!(found.contains(function), "{f}: {found}");
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// The check of this answer needs parameters that don't add up to an integer.
#[test]
fn a_product_of_powers_with_three_symbolic_parameters() {
    let c = Context::new();
    let found = integrated(&c, "(e*x)**m*(f + g*x)*(b*x + c*x**2)**p");
    assert!(found.contains("hyper"), "{found}");
    assert!(!found.contains("Integral"), "{found}");
}

/// Logarithms and a linear factor beside symbolic powers. The sum over the
/// terms of a binomial series has a repeated denominator for each of them.
#[test]
fn logarithms_and_linear_factors_times_symbolic_powers() {
    let c = Context::new();
    for (f, parameters) in [
        ("(d + e*x**2)**q*(a + b*log(c*x**n))", "(3/2, 3/2)"),
        ("x**m*log(x)**2*(1 + x)**q", "(m + 2, m + 2, m + 2)"),
        (
            "x**m*(a + b*log(c*(d + e*x)**n))*(f + g*log(c*(d + e*x)**n))",
            "(-m - 1, -m - 1, -m - 1)",
        ),
        ("x*log(x)**2*(d + e*x)**q", "(3, 3, 3)"),
        (
            "(g*x)**q*log(f*x**m)*(a + b*log(c*(d + e*x)**n))",
            "(q + 3, q + 3)",
        ),
        ("(c + d*x)*(b*sin(e + f*x))**n", "(n/2 + 3/2, n/2 + 2)"),
        ("(c + d*x)*sin(x)**n", "(n/2 + 3/2, n/2 + 2)"),
        ("(c + d*x)*(b*cos(e + f*x))**n", "(n/2 + 3/2, n/2 + 2)"),
        ("(c + d*x)*(b*sinh(e + f*x))**n", "(n/2 + 3/2, n/2 + 2)"),
    ] {
        let found = integrated(&c, f);
        assert!(found.contains(parameters), "{f}: {found}");
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// Far from zero the values of this answer overflow, which says nothing.
#[test]
fn an_answer_that_overflows() {
    let c = Context::new();
    let f = "F**(c*(b*x + a))*(g*cosh(e*x + d) + f*sinh(e*x + d))**(3/2)";
    let found = integrated(&c, f);
    assert!(found.contains("hyper"), "{found}");
    assert!(!found.contains("Integral"), "{found}");
}

/// For what Rubi has with whole and half exponents only.
#[test]
fn symbolic_powers_of_sines_and_cosines() {
    let c = Context::new();
    let q = "(a + b*cos(e*x) + c*sin(e*x))**n";
    for f in [
        &format!("(A + B*cos(e*x) + C*sin(e*x))*{q}"),
        "sin(x)**m/(a*cos(x) + b*sin(x))",
        "(g*cos(x))**p*(a + b*sin(x))**m*(c + d*sin(x))",
    ] {
        let found = integrated(&c, f);
        assert!(found.contains("appellf1"), "{f}: {found}");
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// Two sines of the same angle have four singular points in `exp(-2*I*x)`. At a
/// negative integer exponent the distance is from the zero of the other sine.
#[test]
fn products_of_symbolic_powers_of_two_sines() {
    let c = Context::new();
    for (f, first) in [
        (
            "sin(c + d*x)**m*(a*cos(c + d*x) + b*sin(c + d*x))**n",
            "n + 1",
        ),
        ("cos(x)**m*(a*cos(x) + b*sin(x))**n", "n + 1"),
        ("(d*sin(x))**m/(a*cos(x) + b*sin(x))**2", "m + 1"),
        ("cos(x)**m/(a*cos(x) + b*sin(x))**3", "m + 1"),
    ] {
        let found = integrated(&c, f);
        assert!(
            found.contains(&format!("appellf1({first}, ")),
            "{f}: {found}"
        );
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// The sum itself is taken apart, which needs no `appellf1`.
#[test]
fn a_symbolic_power_of_a_sine_times_a_sum_of_two() {
    let c = Context::new();
    for f in [
        "sin(x)**m*(a*cos(x) + b*sin(x))",
        "(d*cos(e + f*x))**m*(a*cos(e + f*x) + b*sin(e + f*x))",
        "cos(x)**m*(a*cos(x) + b*sin(x))",
    ] {
        let found = integrated(&c, f);
        assert!(found.contains("hyper"), "{f}: {found}");
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// What the rules give for `f` by themselves, where no check of the derivative
/// follows; `None` where no rule holds.
fn by_rules_alone(f: &str) -> Option<String> {
    bela_engine::install_all();
    let c = Context::new();
    let (rubi, extension) = (Rubi::shared(&c), Rubi::extension(&c));
    let (rubi, extension) = (rubi.unwrap().unwrap(), extension.unwrap().unwrap());
    let found =
        crate::shared::integrate(&rubi, Some(&extension), &c, &parse(&c, f), &c.symbol("x"));
    found.ok().map(|e| e.to_string())
}

/// Zero, in a form that isn't 0 at once, in a place where a rule would divide
/// by it: no answer by `find`, or one that has a value with 0 itself.
fn no_division_by(find: impl Fn(&str) -> Option<String>, zero_in: impl Fn(&str) -> String) {
    let known = [
        ("((k + 1)**2 - k**2 - 2*k - 1)", "k", "3"),
        (
            "(sin(1)**2 + cos(1)**2 - 1)",
            "sin(1)**2",
            "(1 - cos(1)**2)",
        ),
    ];
    for (zero, part, value) in known {
        let Some(found) = find(&zero_in(zero)) else {
            continue;
        };
        let c = Context::new();
        // For the parser, an integral that is left is a function of two
        // arguments, which keeps a bad part.
        let text = found.replace(part, value).replace("Integral(", "besselj(");
        let at_zero = parse(&c, &text).to_string();
        for bad in ["nan", "zoo"] {
            assert!(!at_zero.contains(bad), "{}: {found}", zero_in(zero));
        }
    }
}

#[test]
fn a_zero_beside_the_cosine_and_a_power_of_a_sine() {
    no_division_by(by_rules_alone, |a| {
        format!("sin(x)**m*({a}*cos(x) + b*sin(x))**n")
    });
}

#[test]
fn a_zero_beside_the_sine_and_a_power_of_a_cosine() {
    no_division_by(by_rules_alone, |b| {
        format!("cos(x)**m*(a*cos(x) + {b}*sin(x))**n")
    });
}

#[test]
fn a_zero_beside_the_cosine_in_a_denominator() {
    no_division_by(by_rules_alone, |a| {
        format!("sin(x)**m/({a}*cos(x) + b*sin(x))**2")
    });
}

#[test]
fn a_zero_beside_the_sine_in_a_denominator() {
    no_division_by(by_rules_alone, |b| {
        format!("cos(x)**m/(a*cos(x) + {b}*sin(x))**2")
    });
}

#[test]
fn a_zero_in_the_exponent_of_a_sum() {
    no_division_by(by_rules_alone, |q| {
        format!("sin(x)**m*(a*cos(x) + b*sin(x))**({q} - 1)")
    });
    no_division_by(by_rules_alone, |q| {
        format!("cos(x)**m*(a*cos(x) + b*sin(x))**({q} - 1)")
    });
}

#[test]
fn a_zero_in_the_exponent_beside_a_denominator() {
    // Other rules take about 60 steps here: too many for the stack of a test
    // without optimization.
    let both = || {
        no_division_by(by_rules_alone, |q| {
            format!("sin(x)**({q} - 1)/(a*cos(x) + b*sin(x))**2")
        });
        no_division_by(by_rules_alone, |q| {
            format!("cos(x)**({q} - 1)/(a*cos(x) + b*sin(x))**2")
        });
    };
    let thread = std::thread::Builder::new().stack_size(64 << 20);
    thread.spawn(both).unwrap().join().unwrap();
}

/// The whole integration, where 0 is found before the power rules, which
/// have no condition on it.
fn answered(f: &str) -> Option<String> {
    Some(integrated(&Context::new(), f))
}

#[test]
fn a_zero_inside_of_a_power_of_a_sine() {
    no_division_by(answered, |d| {
        format!("({d}*sin(x))**m*(a*cos(x) + b*sin(x))")
    });
}

#[test]
fn a_zero_inside_of_a_power_of_a_cosine() {
    no_division_by(answered, |d| {
        format!("({d}*cos(x))**m*(a*cos(x) + b*sin(x))")
    });
}

/// The arctangent is a difference of two logarithms.
#[test]
fn an_inverse_tangent_times_a_logarithm() {
    let c = Context::new();
    for f in [
        "log(f + g*x**2)*atan(c*x)/x",
        "(d + e*log(f + g*x**2))*(a + b*atanh(c*x))/x",
    ] {
        let found = integrated(&c, f);
        assert!(found.contains("polylog(3"), "{f}: {found}");
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}

/// By parts, where the integral that is left has an answer.
#[test]
fn a_dilogarithm_of_a_rational_function() {
    bela_engine::install_all();
    let c = Context::new();
    let (rubi, extension) = (Rubi::shared(&c), Rubi::extension(&c));
    let (rubi, extension) = (rubi.unwrap().unwrap(), extension.unwrap().unwrap());
    let x = c.symbol("x");
    let by_rules =
        |f: &str| crate::shared::integrate(&rubi, Some(&extension), &c, &parse(&c, f), &x);
    for f in ["polylog(2, x/(1 + x))", "polylog(2, 1 + x**2)/x**2"] {
        let found = by_rules(f).unwrap().to_string();
        assert!(
            found.contains("*polylog(2") || found.contains("polylog(2, x**2 + 1)/x"),
            "{f}: {found}"
        );
    }
    for f in ["polylog(2, 1 + x + x**3)", "polylog(3, x/(1 + x))"] {
        assert!(by_rules(f).is_err(), "{f}");
    }
}

/// What Rubi can do alone is not left to the other rules.
#[test]
fn an_answer_of_rubi_stays() {
    bela_engine::install_all();
    let c = Context::new();
    let (rubi, extension) = (Rubi::shared(&c), Rubi::extension(&c));
    let (rubi, extension) = (rubi.unwrap().unwrap(), extension.unwrap().unwrap());
    let x = c.symbol("x");
    for f in [
        "1/(sqrt(1 + x**2)*sqrt(2 + 3*x**2))",
        "x**2*(a + b*x**2)**3/sqrt(k + x**2)",
        "sin(x)**2*cos(x)**3*exp(2*x)",
        "log(k*x)**2/x**3",
    ] {
        let f = parse(&c, f);
        let alone = crate::shared::integrate(&rubi, None, &c, &f, &x).unwrap();
        let with = crate::shared::integrate(&rubi, Some(&extension), &c, &f, &x);
        assert_eq!(alone, with.unwrap());
    }
}

/// Coefficients that multiply out to many terms, and a pair that cancels.
#[test]
fn a_long_sum_is_gathered() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let mut terms = vec!["(a**2 - b**2)/(a - b)**9*log(x) - (a + b)/(a - b)**8*log(x)".into()];
    for k in 1..=9 {
        terms.push(format!("x*(a**{k} + b)*sqrt(x + k)/(a - b)**{k}"));
        terms.push(format!("x*(b - a**{k})*sqrt(x + k)/(a - b)**{k}"));
    }
    let sum = terms.join(" + ");
    let long = parse(&c, &sum);
    let short = crate::gathered::gathered(&c, &long, &x).unwrap();
    assert!(!short.to_string().contains("log"), "{short}");
    assert!(short.to_string().len() < sum.len() / 2, "{short}");
    let at = |e: &Expr| {
        let at = [("a", "7/3"), ("b", "2/5"), ("k", "3"), ("x", "5/4")];
        let at: Vec<_> = at
            .iter()
            .map(|(s, v)| (c.symbol(s), parse(&c, v)))
            .collect();
        c.evalf(&c.subs_dict(e, &at).unwrap(), 12, &Default::default())
    };
    assert_eq!(
        at(&long).unwrap().to_string(),
        at(&short).unwrap().to_string()
    );
}

/// Each power of the linear factor is one more pair of parameters.
#[test]
fn polynomials_times_powers_of_hyperbolic_functions() {
    let c = Context::new();
    for (f, parameters) in [
        (
            "(c + d*x)**2*(b*sinh(e + f*x))**n",
            "(1 - n/2, 1 - n/2, 1 - n/2)",
        ),
        ("(c + d*x)*(b*cosh(e + f*x))**n", "(1 - n/2, 1 - n/2)"),
        (
            "x**(3*n - 1)*sinh(c + d*x**n)**p",
            "(1 - p/2, 1 - p/2, 1 - p/2)",
        ),
        (
            "(e*x)**(2*n - 1)*(b*sinh(c + d*x**n))**p",
            "(p/2 + 3/2, p/2 + 2)",
        ),
        ("(h + i*x)**q*log(c*x)**2/x", "(1 - q, 1 - q, 1 - q)"),
        (
            "(a + b*asinh(c + d*x))**4/sqrt(c*e + d*e*x)",
            "(3/4, 3/4, 3/4, 3/4)",
        ),
    ] {
        let found = integrated(&c, f);
        assert!(found.contains(parameters), "{f}: {found}");
        assert!(!found.contains("Integral"), "{f}: {found}");
    }
}
