//! What comes back for one of SymPy's hints when its answer has no value.

use bela_core::function::FunctionHead;
use bela_core::{Context, Error, Expr, Result};
use bela_ode::pde::PdeAllValue;
use bela_pde::{PdeAnswer, pdsolve};

const VARIABLE: &str = "1st_linear_variable_coeff";

fn context() -> Context {
    bela_engine::install_all();
    Context::new()
}

fn read(c: &Context, text: &str) -> Expr {
    bela_parsing::sympy::parse_expr(c, text).unwrap_or_else(|_| panic!("cannot read {text}"))
}

fn solve(c: &Context, equation: &str, hint: &str) -> Result<PdeAnswer> {
    let f = FunctionHead::undefined("F", &[])?;
    let u = read(c, "u(x, y)");
    pdsolve(c, &read(c, equation), Some(&u), hint, &f, &[])
}

/// The named hint is refused, its entry among all is the error, and without a
/// hint there is an answer.
fn refused_but_solved(equation: &str, message: &str) {
    let c = context();
    let Err(Error::NotImplemented(text)) = solve(&c, equation, VARIABLE) else {
        panic!("{equation} has an answer under the hint");
    };
    assert!(text.contains(message), "{text}");
    let Ok(PdeAnswer::All(all)) = solve(&c, equation, "all") else {
        panic!("{equation} has no dictionary");
    };
    let (_, entry) = all.iter().find(|(h, _)| h == VARIABLE).expect("an entry");
    assert!(matches!(
        entry,
        PdeAllValue::Failed(Error::NotImplemented(_))
    ));
    assert!(solve(&c, equation, "default").is_ok());
}

#[test]
fn an_answer_that_is_nan_is_refused() {
    refused_but_solved(
        "Derivative(u(x, y), x) + (a*y + b*x**n)*Derivative(u(x, y), y)",
        "without a hint",
    );
}

#[test]
fn characteristics_without_an_inverse_are_no_index_error() {
    for equation in [
        "f(x)*Derivative(u(x, y), x) + g(y)*Derivative(u(x, y), y)",
        "Derivative(u(x, y), x) + (a*y + b*y**k)*Derivative(u(x, y), y)",
        "f(x)*Derivative(u(x, y), x) + g(y)*Derivative(u(x, y), y) - u(x, y)",
    ] {
        refused_but_solved(equation, "characteristics");
    }
}

#[test]
fn an_answer_that_the_check_cannot_evaluate_comes_back() {
    let c = context();
    let equation = "y*Derivative(u(x, y), y) - totient(x)*u(x, y)";
    let Ok(PdeAnswer::Solutions(s)) = solve(&c, equation, VARIABLE) else {
        panic!("no answer");
    };
    assert_eq!(s.list()[0].to_string(), "Eq(u(x, y), y**totient(x)*F(x))");
}
