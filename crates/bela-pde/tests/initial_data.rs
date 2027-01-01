//! Initial data hold in full, or the equation is refused.

mod support;

use bela_core::Error;
use support::solve;

fn refused(equation: &str, data: &[(&str, &str)]) -> String {
    match solve(equation, data) {
        Err(Error::NotImplemented(text)) => text,
        other => panic!("{equation} with {data:?}: {other:?}"),
    }
}

#[test]
fn every_entry_has_to_hold() {
    let (on_x, wrong, right) = (("u(x, 0)", "x"), ("u(0, y)", "y"), ("u(0, y)", "-y"));
    for data in [[on_x, wrong], [wrong, on_x]] {
        let text = refused("p + q", &data);
        assert!(text.contains(data[1].0), "{text}");
    }
    assert_eq!(
        solve("p + q", &[on_x, right]).unwrap(),
        "Eq(u(x, y), x - y)"
    );
}

#[test]
fn a_root_takes_the_branch_of_the_data() {
    for (equation, data, answer) in [
        ("U*p + q - x", ("u(x, 0)", "x"), "x"),
        ("x*p + 2*y*q", ("u(x, 1)", "x"), "x/sqrt(y)"),
        ("x*p + 2*y*q", ("u(x, 1)", "f(x)"), "f(x/sqrt(y))"),
    ] {
        assert_eq!(
            solve(equation, &[data]).unwrap(),
            format!("Eq(u(x, y), {answer})")
        );
    }
}

#[test]
fn a_rotation_in_three_variables_has_no_root() {
    let equation = "y*Derivative(u(x, y, z), x) - x*Derivative(u(x, y, z), y) \
                    + Derivative(u(x, y, z), z)";
    match solve(equation, &[("u(x, y, 0)", "x")]) {
        Ok(answer) => assert!(!answer.contains("sqrt"), "{answer}"),
        Err(e) => assert!(matches!(e, Error::NotImplemented(_)), "{e:?}"),
    }
}

#[test]
fn data_met_for_positive_points_only_are_refused() {
    refused("y*p - x*q", &[("u(x, 0)", "x")]);
    refused("sin(x)*p + q", &[("u(x, 0)", "x")]);
    // These are met at all points.
    assert_eq!(
        solve("y*p - x*q", &[("u(x, 0)", "x**2")]).unwrap(),
        "Eq(u(x, y), x**2 + y**2)"
    );
    // The data have values for positive points only.
    assert_eq!(
        solve("p + q", &[("u(x, 0)", "log(x)")]).unwrap(),
        "Eq(u(x, y), log(x - y))"
    );
}
