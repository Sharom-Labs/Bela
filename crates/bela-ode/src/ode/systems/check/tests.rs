use super::*;
use bela_parsing::sympy::parse_expr;

#[test]
fn piecewise_system_check_proves_both_parameter_branches() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let parse = |s: &str| parse_expr(&c, s).unwrap();
    let ode = parse("Derivative(f(t), t) - exp(a*b*t)");
    let candidate = |on_zero| {
        parse(&format!(
            "Eq(f(t), Piecewise((exp(a*b*t)/(a*b), Ne(a*b, 0)), ({on_zero}, True)))"
        ))
    };
    for (on_zero, passes) in [("t", true), ("2*t", false)] {
        let (passed, _) =
            checksysodesol(&c, std::slice::from_ref(&ode), &[candidate(on_zero)], None).unwrap();
        assert_eq!(passed, passes);
    }
}
