//! Equations for which the check has no numbers, or SymPy's method no answer.

mod support;

use bela_core::assume::Fact;
use bela_core::function::FunctionHead;
use bela_core::{Context, Error};
use bela_pde::{PdeAnswer, pdsolve};
use support::solve;

#[test]
fn one_variable_is_no_partial_differential_equation() {
    let answer = solve("Derivative(u(x), x)", &[]);
    assert!(
        matches!(answer, Err(Error::NotImplemented(_))),
        "{answer:?}"
    );
}

#[test]
fn imaginary_coefficients_are_solved_or_refused() {
    for equation in ["I*p + q", "p + I*q"] {
        match solve(equation, &[]) {
            Ok(answer) => assert!(answer.starts_with("Eq(u(x, y), F("), "{answer}"),
            Err(e) => assert!(matches!(e, Error::NotImplemented(_)), "{e:?}"),
        }
    }
}

#[test]
fn large_numbers_are_solved() {
    for (equation, answer) in [
        ("299792458*p + q", "F(x - 299792458*y)"),
        ("p + 10**5*q", "F(100000*x - y)"),
        (
            "p + q - 10**12",
            "500000000000*x + 500000000000*y + F(x - y)",
        ),
        ("x*p + y*q - 10**10", "F(y/x) + 10000000000*log(x)"),
    ] {
        assert_eq!(
            solve(equation, &[]).unwrap(),
            format!("Eq(u(x, y), {answer})")
        );
    }
}

#[test]
fn functions_without_a_numerical_value_are_solved() {
    for (equation, part) in [
        ("p + q - besselj(0, x)", "hyper("),
        ("p + q - totient(x)", "totient("),
    ] {
        let answer = solve(equation, &[]).unwrap();
        assert!(answer.contains(part) && answer.contains("F("), "{answer}");
    }
}

#[test]
fn a_hypergeometric_answer_comes_back() {
    let answer = solve("p/x + (x + y)*q + x*y*U", &[]).unwrap();
    assert!(answer.contains("F("), "{answer}");
}

#[test]
fn a_noncommutative_right_side_is_solved() {
    bela_engine::install_all();
    let c = Context::new();
    let a = c
        .symbol_with("A", &[(Fact::Commutative, false)])
        .expect("a symbol");
    let left = support::read(&c, "Derivative(u(x, y), x) + Derivative(u(x, y), y)");
    let equation = bela_ode::ode::util::sub(&c, &left, &a);
    let f = FunctionHead::undefined("F", &[]).expect("a function");
    let Ok(PdeAnswer::Solutions(s)) = pdsolve(&c, &equation, None, "default", &f, &[]) else {
        panic!("no answer");
    };
    let answer = s.list()[0].to_string();
    assert!(
        answer.contains('A') && answer.contains("F(x - y)"),
        "{answer}"
    );
}
