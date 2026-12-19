use bela_core::{
    Context,
    display::{srepr, to_str},
};
use bela_parsing::sympy::{Fail, parse_expr};
fn p(s: &str) -> String {
    to_str(&parse_expr(Context::global(), s).unwrap())
}

#[test]
fn parses() {
    bela_engine::install_all();
    assert_eq!(p("x**2 + sin(x)"), "x**2 + sin(x)");
    assert_eq!(p("x^2 - 1/2"), "x**2 - 1/2");
    assert_eq!(p("-2**2"), "-4");
    assert_eq!(p("2**-1"), "1/2");
    assert_eq!(p("f(x, y) + n!"), "f(x, y) + factorial(n)");
    assert_eq!(p("(1, x)"), "(1, x)");
    assert_eq!(p("((1, x), (y,))"), "((1, x), (y,))");
    assert_eq!(p("(True, False)"), "(True, False)");
    assert_eq!(
        p("Piecewise((x, x > 0), (-x, True))"),
        "Piecewise((x, 0 < x), (-x, True))"
    );
    assert_eq!(p("x < 2*y"), "x < 2*y");
    let context = Context::global();
    assert_eq!(
        parse_expr(context, "0 < x <= y < 1").unwrap(),
        parse_expr(context, "(0 < x) & (x <= y) & (y < 1)").unwrap()
    );
    assert_eq!(p("3j"), "3*I");
    assert_eq!(p("7 // 2 + 7 % 3"), "4");
    assert_eq!(p("0x10 + 1_000"), "1016");
    assert_eq!(
        srepr(&parse_expr(Context::global(), "1.5").unwrap()),
        "Float('1.5', precision=53)"
    );
    for bad in ["x.y", "lambda x: x", "Matrix([1])", "x == y", "f(x=1)"] {
        assert!(
            matches!(
                parse_expr(Context::global(), bad),
                Err(Fail::Unsupported(_))
            ),
            "{bad}"
        );
    }
    assert!(matches!(
        parse_expr(Context::global(), "x +"),
        Err(Fail::Syntax(_))
    ));
}
