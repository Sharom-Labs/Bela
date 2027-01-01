//! First-order equations whose characteristics need more than one step.

mod support;

use support::solve;

fn solves(equation: &str, answer: &str) {
    match solve(equation, &[]) {
        Ok(found) => assert_eq!(found, format!("Eq(u(x, y), {answer})"), "{equation}"),
        Err(e) => panic!("{equation}: {e:?}"),
    }
}

#[test]
fn a_riccati_equation_with_a_visible_solution() {
    // y = a*x and y = a*sin(x) solve y' = rate.
    solves(
        "p + (f(x)*y**2 - a**2*x**2*f(x) + a)*q",
        "F(Integral(f(x)*exp(2*a*Integral(x*f(x), x)), x) + \
         exp(2*a*Integral(x*f(x), x))/(-a*x + y))",
    );
    let answer = solve("p + (f(x)*y**2 - a**2*f(x)*sin(x)**2 + a*cos(x))*q", &[]).unwrap();
    assert!(answer.contains("Integral(f(x)*sin(x), x)"), "{answer}");
}

#[test]
fn integrals_stay_where_no_closed_form_holds_for_either_sign() {
    solves(
        "p + a*sin(b*x)**k*cos(c*y)**n*q",
        "F(a*Integral(sin(b*x)**k, x) - Integral(cos(c*y)**(-n), y))",
    );
    let equation = "Derivative(u(x, y, z), x) + a*Derivative(u(x, y, z), y) \
                    + b*Derivative(u(x, y, z), z) - c*tanh(k*x)**n*u(x, y, z)";
    assert_eq!(
        solve(equation, &[]).unwrap(),
        "Eq(u(x, y, z), F(a*x - y, b*x - z)*exp(c*Integral(tanh(k*x)**n, x)))"
    );
}

#[test]
fn a_long_answer_gives_way_to_a_short_one() {
    solves(
        "p + a*cos(k*x)*cos(n*y)*q",
        "F(a*n*sin(k*x) - k*atanh(sin(n*y)))",
    );
}
