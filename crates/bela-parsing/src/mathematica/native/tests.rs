use super::*;
use bela_core::display::to_str;

fn p(s: &str) -> String {
    let c = Context::global();
    to_str(&parse_expr(c, s).unwrap())
}

#[test]
fn every_table_function_is_native() {
    crate::test_support::install_subsystems();
    for h in [
        "Exp",
        "Sin",
        "Cos",
        "Tan",
        "Cot",
        "Sec",
        "Csc",
        "ArcSin",
        "ArcCos",
        "ArcCot",
        "ArcSec",
        "ArcCsc",
        "Sinh",
        "Cosh",
        "Tanh",
        "Coth",
        "Sech",
        "Csch",
        "ArcSinh",
        "ArcCosh",
        "ArcTanh",
        "ArcCoth",
        "ArcSech",
        "ArcCsch",
        "Im",
        "Re",
        "Polylog",
        "Sign",
        "Mod",
        "Max",
        "Min",
        "Pochhammer",
        "ExpIntegralEi",
        "SinIntegral",
        "CosIntegral",
        "AiryAi",
        "AiryAiPrime",
        "AiryBi",
        "AiryBiPrime",
        "LogIntegral",
    ] {
        let n = func_name(h).unwrap();
        assert!(Func::from_name(n).is_some(), "{h} -> {n}");
    }
}

#[test]
fn parses() {
    crate::test_support::install_subsystems();
    assert_eq!(p("Sin[x]^2 Tan[y]"), "sin(x)**2*tan(y)");
    assert_eq!(p("x + 2 y - 3"), "x + 2*y - 3");
    assert_eq!(p("Log[2, 8]"), "3");
    assert_eq!(p("Sqrt[4] + Log10[100]"), "4");
    assert_eq!(p("ArcTan[x, y]"), "atan2(y, x)");
    assert_eq!(p("{1, 2.5, Pi}"), "(1, 2.5, pi)");
    assert_eq!(p("F[7, 5, 3]"), "F(7, 5, 3)");
    assert_eq!(p("f[x]'"), "Derivative(f(x))");
    assert_eq!(p("Derivative[f[x], x]"), "Derivative(f(x), x)");
    assert_eq!(p("x < y"), "x < y");
    assert!(matches!(
        parse_expr(Context::global(), "Simplify[x]"),
        Err(Fail::Unsupported(_))
    ));
    assert!(matches!(
        parse_expr(Context::global(), "x &&"),
        Err(Fail::Syntax(_))
    ));
}
