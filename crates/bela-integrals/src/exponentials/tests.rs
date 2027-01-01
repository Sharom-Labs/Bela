use bela_parsing::sympy::parse_expr;

use super::antiderivative;
use crate::expr::{Context, Expr, Node, Special};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::rule_based::verify;

fn parse(c: &Context, source: &str) -> Expr {
    crate::test_support::install_subsystems();
    parse_expr(c, source).unwrap()
}

/// The antiderivative of `source`, which has to be right and without `I`.
fn integral(c: &Context, source: &str) -> Expr {
    let (f, x) = (parse(c, source), c.symbol("x"));
    let found = antiderivative(c, &f, &x).unwrap_or_else(|| panic!("no answer for {source}"));
    let e = found.primitive;
    let unit = |n: &Expr| matches!(n.node(), Node::Special(Special::ImaginaryUnit));
    assert!(!crate::has_node(&e, unit), "{source}: {e}");
    assert!(verify::antiderivative(c, &f, &x, &e), "{source}: {e}");
    e
}

#[test]
fn reciprocal_functions_are_rewritten() {
    let c = Context::new();
    for source in [
        "sech(x)*sech(x + a)",
        "csch(x)**2*sinh(x + a)",
        "sec(x)*sec(x + a)",
        "csc(b*x + a)*csc(b*x + d)",
        "csc(x)**2*sec(x + a)",
        "coth(x)*csch(x + a)",
        "sin(2*acsc(b*x + a))**2",
        "cosh(2*asinh(x + a))*x",
        "tan(2*atan(x + a))",
    ] {
        integral(&c, source);
    }
}

#[test]
fn simple_integrals_have_short_answers() {
    let c = Context::new();
    for (source, expected) in [
        ("sec(x)**2", "sin(x)/cos(x)"),
        ("csch(x)**2", "-cosh(x)/sinh(x)"),
        ("cos(x)**2", "x/2 + sin(2*x)/4"),
        ("tan(x + a)", "-log(cos(x + a))"),
    ] {
        let e = integral(&c, source);
        assert_eq!(e, parse(&c, expected), "{source}");
    }
}

/// The antiderivatives of positive functions grow from every point to the next.
#[test]
fn a_smooth_integrand_has_an_answer_without_jumps() {
    let c = Context::new();
    let x = c.symbol("x");
    for source in [
        "1/(5 + 4*cos(x))",
        "1/(5 + 3*sin(x + 1))",
        "(2 + sin(x))/(5 + 3*cos(x))",
        "1/(5 + 8*cos(x)*sin(x))",
    ] {
        let e = integral(&c, source);
        let mut last = f64::NEG_INFINITY;
        for j in -40..40 {
            let at = c.subs_(&e, &x, &c.rat(j.into(), 4.into())).unwrap();
            let value = bela_ball_eval::evaluate_at(&at, 128).unwrap();
            let value: f64 = value.midpoint().round_f64();
            assert!(value > last, "{source}: {e} at {j}/4");
            last = value;
        }
    }
}

#[test]
fn other_integrands_are_refused_at_once() {
    let c = Context::new();
    let x = c.symbol("x");
    for source in [
        "x**2 + 1",
        "exp(x)/(exp(2*x) + 1)",
        "sqrt(sin(x))",
        "sin(x)**n",
        "log(sin(x))",
        "sin(sin(x))",
        "I*sin(x)",
        "asin(x)*sin(x)",
    ] {
        let found = super::rewrite::applies(&parse(&c, source), &x);
        assert!(found.is_none(), "{source}");
    }
}

#[test]
fn integrals_that_are_not_elementary_have_no_answer() {
    let c = Context::new();
    let x = c.symbol("x");
    for source in ["sin(x)/x", "x/sin(x)", "cos(x**2)", "x*tanh(x)"] {
        let f = parse(&c, source);
        assert!(antiderivative(&c, &f, &x).is_none(), "{source}");
    }
}

/// Such a multiple becomes a degree.
#[test]
fn large_multiples_of_inverse_functions_are_refused() {
    let c = Context::new();
    let x = c.symbol("x");
    for source in ["tan(41*atan(x))", "sinh(-10**5*asinh(x))"] {
        let f = parse(&c, source);
        assert!(super::rewrite::rewritten(&c, &f, &x).is_none(), "{source}");
    }
}

#[test]
fn products_of_laurent_polynomials_count_as_work() {
    use super::Kind;
    use super::emission::Field;
    use super::polynomial::{Gaussian, Laurent};
    let c = Context::new();
    let variables = vec![super::Variable {
        symbol: c.symbol("w"),
        kind: Kind::Phase,
        angle: c.symbol("x"),
        has_x: true,
    }];
    let p =
        |shift: i64| Laurent::from_terms((0..60).map(|n| (vec![n * n + shift], Gaussian::one())));
    let (_, used) = bela_par::work::limited(1_000_000, || p(0).times(&p(1))).unwrap();
    assert!(used >= 3_600);
    // Every pair of these is multiplied, unless the work runs out.
    let field = Field { c: &c, variables };
    let factors: Vec<_> = (0..40).map(|n| (p(n), 1)).collect();
    let mut all = vec![];
    assert!(bela_par::work::limited(20_000, || all = field.merged(factors)).is_none());
    assert_eq!(all.len(), 40);
}

mod properties {
    use super::*;
    use proptest::prelude::*;

    fn function(arguments: [&'static str; 2]) -> impl Strategy<Value = String> {
        let circular = prop::sample::select(vec!["sin", "cos", "tan", "sec", "csc", "cot"]);
        let argument = prop::sample::select(arguments.to_vec());
        (circular, argument, 1..3).prop_map(|(f, u, n)| format!("{f}({u})**{n}"))
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(12))]

        /// The derivative of a product of such functions is integrated.
        #[test]
        fn a_derivative_is_integrated(
            f in function(["x", "x + b"]),
            g in function(["x + a", "2*x"]),
            hyperbolic: bool,
        ) {
            let c = Context::new();
            let mut source = format!("{f}*{g}");
            if hyperbolic {
                for (from, to) in [("sin(", "sinh("), ("cos(", "cosh("), ("tan(", "tanh("),
                    ("sec(", "sech("), ("csc(", "csch("), ("cot(", "coth(")] {
                    source = source.replace(from, to);
                }
            }
            let derivative = crate::diff::diff(&parse(&c, &source), &c.symbol("x")).unwrap();
            integral(&c, &derivative.to_string());
        }
    }
}
