//! Integrals over towers of exponentials and logarithms, each judged by its
//! derivative.
use bela_ball_eval::{Ball, ComplexBall, Dyadic, ball_sign, evaluate_complex_at};
use bela_parsing::sympy::parse_expr;

use super::super::check::is_wrong;
use super::super::integrate::{RischOptions, risch_integrate_separate};
use crate::expr::{Context, Expr};
#[allow(unused_imports)]
use crate::prelude::*;

/// Whether `a` and `b` are the same number at enough points.
fn agree(a: &Expr, b: &Expr, x: &Expr) -> bool {
    let ball = |n: i64| Ball::exact(Dyadic::new(n.into(), -4).unwrap());
    let mut same = 0;
    // The last ones are for towers with large constants in exponents.
    let points = [
        (21, 0),
        (35, 0),
        (9, 5),
        (-6, 7),
        (13, -4),
        (5, 0),
        (-330, 3),
        (-310, 7),
    ];
    for (re, im) in points {
        let (re, im) = (ball(re), ball(im));
        let at = [(x.clone(), ComplexBall { re, im })];
        let value = |e| evaluate_complex_at(e, &at, 256).ok();
        let (Some(a), Some(b)) = (value(a), value(b)) else {
            continue;
        };
        let precision = bela_ball::Precision::new(256).unwrap();
        let Ok(d) = a.sub(&b, precision) else {
            continue;
        };
        if [&d.re, &d.im].iter().any(|d| {
            matches!(
                ball_sign(d),
                Ok(bela_ball_eval::Sign::Positive | bela_ball_eval::Sign::Negative)
            )
        }) {
            return false;
        }
        same += 1;
    }
    same >= 2
}

fn integrate(c: &Context, f: &Expr) -> (Expr, Expr) {
    let x = c.symbol("x");
    risch_integrate_separate(c, f, &x, None, &RischOptions::default())
        .unwrap_or_else(|e| panic!("{f}: {e:?}"))
}

/// The integral of `f` has to be elementary and right.
fn solves(c: &Context, f: &Expr) {
    let x = c.symbol("x");
    let (r, i) = integrate(c, f);
    assert!(i.is_zero(), "{f}: {r} + {i}");
    let derivative = crate::diff::diff(&r, &x).unwrap();
    assert!(agree(&derivative, f, &x), "{f}: {r}");
}

fn solves_all(sources: &[&str]) {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for source in sources {
        solves(&c, &parse_expr(&c, source).unwrap());
    }
}

/// The derivatives of these have to be integrated.
fn finds_all(sources: &[&str]) {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for source in sources {
        let e = parse_expr(&c, source).unwrap();
        solves(&c, &crate::diff::diff(&e, &c.symbol("x")).unwrap());
    }
}

#[test]
fn a_tower_that_needs_both_kinds_in_one_pass() {
    finds_all(&[
        "x*exp(exp(x)*log(x))",
        "exp(x/(log(log(x)) + x))",
        "(x + 1)*exp(log(x)*exp(x*exp(2)))/x",
    ]);
}

#[test]
fn exponentials_whose_exponents_are_multiples() {
    solves_all(&["exp(x) + x*exp(2*x + 2) + exp(4*x + 4)"]);
    finds_all(&["x*exp(x/2)/(exp(x) + 1)", "exp(3*x + 1)/(x + exp(2*x))"]);
}

#[test]
fn logarithmic_derivatives_with_parameters() {
    finds_all(&[
        "(x**2 - 1)*exp(exp(x)*log(x + 1)/x)",
        "x*exp(2*x + exp(x)/(x + log(x)))",
        "exp(1/(x*log(x)) - x)/log(x)",
    ]);
}

#[test]
fn constant_residues_of_several_factors() {
    finds_all(&[
        "log(exp(x) + x*log(x)) + 2*log(log(x) - x)",
        "3*log(x*exp(x) + 1) - log(log(x) + exp(x))/2",
    ]);
}

#[test]
fn constants_with_a_relation() {
    solves_all(&["x*log(4)/(x**2 + log(2)) + exp(x + 1)/(exp(x) + 1)"]);
    finds_all(&[
        "log(4)*exp(x)/(x*log(2) + exp(x))",
        "x*exp(x/4)/(exp(1/2)*x + exp(x/4 - 1/2))",
        "x/(x*exp(1/4) + exp(1/2)*log(x))",
        "log(x*exp(x) + x*(log(3) + I*pi)**2)",
        "exp(x)/(x + log(6) + log(2)*log(3))",
    ]);
}

/// The difference of these constants is zero, which the coefficient field does
/// not see. There may be no answer, but none that is wrong.
#[test]
fn a_hidden_zero_gives_no_wrong_answer() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for source in [
        "(log(4) - 2*log(2))*exp(x**2) + x",
        "exp(x)/((log(4) - 2*log(2))*x + exp(x))",
        "1/(log(x)*(exp(1/2)**2 - E) + x)",
        "exp(x + 1)/(exp(x + 1) - E*exp(x) + x)",
    ] {
        let f = parse_expr(&c, source).unwrap();
        let found = risch_integrate_separate(&c, &f, &x, None, &RischOptions::default());
        if let Ok((r, i)) = found {
            assert!(!is_wrong(&c, &f, &x, &r, &i), "{source}: {r} + {i}");
        }
    }
}

#[test]
fn integrals_that_are_not_elementary_stay_so() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    for source in [
        "exp(exp(x))/x",
        "exp(x)/(x + 1)",
        "log(2)*exp(x**2) + log(4)*x",
        "exp(1/4)/log(x) + exp(1/2)*x",
        "log(x)/(x + 1) + exp(x + 1)",
        "exp(x*log(x))",
    ] {
        let (r, i) = integrate(&c, &parse_expr(&c, source).unwrap());
        assert!(crate::is_integral(&i), "{source}: {r} + {i}");
    }
}

/// Two problems by Waldek Hebisch from the integration tests of Nasser M.
/// Abbasi, <https://www.12000.org/my_notes/CAS_integration_tests/>.
#[test]
fn problems_of_a_public_collection() {
    solves_all(&[
        "((4 - 2*x)*log(exp(3)*exp(5 + x)) + 12*x - 20)\
         *log(1/5*(2*x**2*log(exp(3)*exp(5 + x)) - 10*x**2)/exp(x))\
         /(x*log(exp(3)*exp(5 + x)) - 5*x)",
        "1/50*((-25*log(x) + 25)*exp(1/2*log(x)/x)\
         + ((-4*x**2 - 4*x)*exp(3 - x) - 4*x**3 + 2*x**2)*exp((exp(3 - x) - x**2)/x)**2)/x**2",
    ]);
}

/// A generator with a fixed sequence.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, n: u64) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n) as usize
    }
}

/// `F` over a random tower: its derivative has to be integrated again.
#[test]
fn derivatives_over_random_towers_are_integrated() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let mut n = Numbers(5);
    let constants = ["1", "2", "-3", "log(2)", "log(4)", "E", "exp(3)", "5/2"];
    for _ in 0..5 {
        let mut monomials = vec!["x".to_string()];
        for _ in 0..2 {
            let a = monomials[n.below(monomials.len() as u64)].clone();
            let k = constants[n.below(8)];
            monomials.push(match n.below(3) {
                0 => format!("exp({a} + {k})"),
                1 => format!("exp(x*({a}))"),
                _ => format!("log(({a})**2 + {}*x)", 1 + n.below(4)),
            });
        }
        let mut part = || {
            let (i, j) = (n.below(3), n.below(3));
            let k = constants[n.below(8)];
            format!("(({})*({k}) + ({}))", monomials[i], monomials[j])
        };
        let source = format!("{}*{}/(x + {})", part(), part(), part());
        let e = parse_expr(&c, &source).unwrap();
        solves(&c, &crate::diff::diff(&e, &c.symbol("x")).unwrap());
    }
}
