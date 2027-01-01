//! The wave and heat equations with large speeds, sources, and data with
//! corners, and data moved along a linear flow.

mod support;

use support::solve;

fn solves(equation: &str, data: &[(&str, &str)], answer: &str) {
    match solve(equation, data) {
        Ok(found) => assert_eq!(found, answer, "{equation}"),
        Err(e) => panic!("{equation}: {e:?}"),
    }
}

const WAVE: &str = "Derivative(u(x, y), y, y) - 299792458**2*Derivative(u(x, y), x, x)";

#[test]
fn a_wave_with_the_speed_of_light() {
    solves(
        WAVE,
        &[],
        "Eq(u(x, y), F(x + 299792458*y) + G(x - 299792458*y))",
    );
    solves(
        WAVE,
        &[("u(x, 0)", "f(x)"), ("y: u(x, 0)", "g(x)")],
        "Eq(u(x, y), f(x - 299792458*y)/2 + f(x + 299792458*y)/2 + \
         Integral(g(x), (x, x - 299792458*y, x + 299792458*y))/599584916)",
    );
}

#[test]
fn sources_of_one_linear_form_each() {
    let operator = "Derivative(u(x, y), x, x) - Derivative(u(x, y), y, y)";
    for (source, particular) in [
        (
            "f(x)",
            "x*Integral(f(x), x) + F(x + y) + G(x - y) - Integral(x*f(x), x)",
        ),
        // The source moves with a wave.
        (
            "f(x - y)",
            "x*Integral(f(xi), (xi, x - y))/2 + F(x + y) + G(x - y)",
        ),
    ] {
        solves(
            &format!("{operator} - {source}"),
            &[],
            &format!("Eq(u(x, y), {particular})"),
        );
    }
}

#[test]
fn heat_data_with_a_corner_or_a_jump() {
    let heat = "Derivative(u(x, t), t) - k*Derivative(u(x, t), x, x)";
    let ends = [("u(0, t)", "0"), ("u(1, t)", "0")];
    let hat = "Eq(u(x, t), Sum(4*exp(-pi**2*k*n**2*t)*sin(pi*n/2)*sin(pi*n*x)/(pi**2*n**2), \
               (n, 1, oo)))";
    for start in ["1/2 - Abs(x - 1/2)", "Min(x, 1 - x)"] {
        solves(heat, &[ends[0], ends[1], ("u(x, 0)", start)], hat);
    }
    let jump = solve(heat, &[ends[0], ends[1], ("u(x, 0)", "Heaviside(x - 1/3)")]).unwrap();
    assert!(
        !jump.contains("Integral") && jump.contains("cos(pi*n/3)"),
        "{jump}"
    );
}

#[test]
fn data_along_a_linear_flow() {
    let rotation = "y*Derivative(u(x, y, z), x) - x*Derivative(u(x, y, z), y) \
                    + Derivative(u(x, y, z), z)";
    solves(
        rotation,
        &[("u(x, y, 0)", "x")],
        "Eq(u(x, y, z), x*cos(z) - y*sin(z))",
    );
    solves(
        &format!("{rotation} - u(x, y, z)"),
        &[("u(x, y, 0)", "f(x, y)")],
        "Eq(u(x, y, z), f(x*cos(z) - y*sin(z), x*sin(z) + y*cos(z))*exp(z))",
    );
}
