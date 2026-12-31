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
    assert!(rules >= 377 && extension.rules.len() >= rules);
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
