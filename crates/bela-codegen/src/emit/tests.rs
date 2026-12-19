use super::*;
use bela_core::Context;

fn program() -> Program {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("in"));
    let s = (&x * &y).sin();
    Program::new(
        &[x.clone(), y.clone()],
        &[&s - &x / &y, &s * x.powi(2), -(&x + 2.5)],
    )
    .unwrap()
}

#[test]
fn cpp_output() {
    crate::test_support::install_subsystems();
    let src = to_cpp(
        &program(),
        &CppOptions {
            scalar: Some("double".into()),
            ..CppOptions::default()
        },
    );
    let body: Vec<&str> = src.lines().skip(5).collect();
    assert_eq!(
        body,
        [
            "inline void evaluate(const double* in, double* out) {",
            "    using std::sin;",
            "    const double x = in[0];",
            "    const double in_1 = in[1];",
            "    const double t0 = sin(x*in_1);",
            "    out[0] = t0 - x/in_1;",
            "    out[1] = x*x*t0;",
            "    out[2] = -x - 2.5;",
            "}",
        ],
        "{src}"
    );
    assert!(to_cpp(&program(), &CppOptions::default()).contains("T(2.5)"));
}

#[test]
fn python_output() {
    crate::test_support::install_subsystems();
    let src = to_python(&program(), &PythonOptions::default());
    let lines: Vec<&str> = src.lines().collect();
    assert_eq!(lines[1], "from math import sin");
    assert_eq!(
        &lines[4..],
        [
            "def evaluate(inputs):",
            "    x, in_1 = inputs",
            "    t0 = sin(x*in_1)",
            "    return [t0 - x/in_1, x*x*t0, -x - 2.5]"
        ]
    );
    let np = to_python(
        &program(),
        &PythonOptions {
            module: PyModule::Numpy,
            ..PythonOptions::default()
        },
    );
    assert!(np.contains("np.sin(x*in_1)"));
}
