//! Equations through the functions that are called from outside.
use super::dsolve::{DsolveOut, OdeOpts, dsolve};
use super::util::*;
use super::{CheckOut, checkodesol_one};
use crate::expr::{Context, Expr};

fn setup() -> Context {
    crate::test_support::install_subsystems();
    Context::new()
}

fn parse(c: &Context, text: &str) -> Expr {
    bela_parsing::sympy::parse_expr(c, text).unwrap()
}

#[test]
fn a_relation_that_is_not_solved_can_be_checked() {
    let c = setup();
    let f = parse(&c, "f(x)");
    let curve = parse(&c, "Eq(f(x)**5 + 9*f(x) + x, 0)");
    for (slope, right) in [("5*f(x)**4 + 9", true), ("5*f(x)**4 + 8", false)] {
        let equation = parse(&c, &format!("({slope})*Derivative(f(x), x) + 1"));
        let found = checkodesol_one(&c, &equation, &curve, &f, None, true).unwrap();
        let passes = match found {
            CheckOut::One(passes, _) => passes,
            CheckOut::IntZero => true,
            CheckOut::Many(_) => panic!("one relation"),
        };
        assert_eq!(passes, right, "{slope}");
    }
}

#[test]
fn lines_of_clairaut_for_any_function_of_the_slope() {
    let c = setup();
    let (f, p) = (parse(&c, "f(x)"), "Derivative(f(x), x)");
    for (shift, line) in [
        (format!("1/sqrt(1 + {p}**2)"), "C1*x + 1/sqrt(C1**2 + 1)"),
        (format!("sin({p})"), "C1*x + sin(C1)"),
        (format!("log({p})"), "C1*x + log(C1)"),
    ] {
        let equation = parse(&c, &format!("f(x) - x*{p} - {shift}"));
        let opts = OdeOpts::default();
        let Ok(DsolveOut::Sols(found)) = dsolve(&c, &equation, Some(&f), true, &opts) else {
            panic!("{shift}");
        };
        let line = eq(&c, &f, &parse(&c, line)).unwrap();
        assert!(found.contains(&line), "{shift}");
    }
}
