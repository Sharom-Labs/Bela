use super::*;
use crate::Context;
use crate::expr::{Func, Special};

fn p(class: Class, e: &Expr) -> String {
    CodePrinter::with_defaults(class)
        .doprint(&Item::Expr(e.clone()), None)
        .unwrap()
}

#[test]
fn cmath_inherits_python_float_literals() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    assert_eq!(
        resolve(Class::Cmath, "Float"),
        resolve(Class::Python, "Float")
    );
    assert_eq!(p(Class::Cmath, &c.float(2.5)), "2.50000000000000");
    assert_eq!(p(Class::Cmath, &c.float(-2.5)), "-2.50000000000000");
}

#[test]
fn python_printers() {
    crate::test_support::install_subsystems();
    bela_special::install();
    let c = Context::global();
    let x = c.symbol("x");
    let half = c.rational(1, 2).unwrap();
    let xh = c.mul([half.clone(), x.clone()]).unwrap();
    assert_eq!(p(Class::Python, &xh), "(1/2)*x");
    assert_eq!(p(Class::Mpmath, &xh), "(mpmath.mpf(1)/mpmath.mpf(2))*x");
    let s = c.sqrt(&x).unwrap();
    assert_eq!(p(Class::Python, &s), "math.sqrt(x)");
    assert_eq!(p(Class::Lambda, &s), "sqrt(x)");
    let inv = c.pow(&x, &c.integer(-1)).unwrap();
    assert_eq!(p(Class::NumPy, &inv), "x**(-1.0)");
    let cot = c.func(Func::Cot, std::slice::from_ref(&x)).unwrap();
    assert_eq!(p(Class::Python, &cot), "(1/math.tan(x))");
    let pi = c.special(Special::Pi);
    assert_eq!(p(Class::SymPy, &pi), "3.1415926535897932");
    assert_eq!(p(Class::Python, &pi), "math.pi");
    let y = c.symbol("y");
    let sum = c.add([x.clone(), y.clone()]).unwrap();
    assert_eq!(p(Class::Python, &sum), "x + y");
}

#[test]
fn other_languages() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let cube = c.pow(&x, &c.int(3)).unwrap();
    assert_eq!(p(Class::C99, &cube), "pow(x, 3)");
    assert_eq!(p(Class::Cxx11, &cube), "std::pow(x, 3)");
    assert_eq!(p(Class::Fortran, &cube), "      x**3");
    assert_eq!(p(Class::Octave, &cube), "x.^3");
    assert_eq!(p(Class::Julia, &cube), "x .^ 3");
    assert_eq!(p(Class::Js, &cube), "Math.pow(x, 3)");
    assert_eq!(p(Class::R, &cube), "x^3");
    assert_eq!(p(Class::Maple, &cube), "x^3");
    assert_eq!(p(Class::Glsl, &cube), "pow(x, 3.0)");
    assert_eq!(p(Class::Mathematica, &cube), "x^3");
    let pi = c.special(Special::Pi);
    assert_eq!(p(Class::C99, &pi), "M_PI");
    let golden = c.mul([c.int(2), c.special(Special::GoldenRatio)]).unwrap();
    assert_eq!(
        p(Class::C99, &golden),
        "const double GoldenRatio = 1.6180339887498948;\n2*GoldenRatio"
    );
    let rel = c.relational(crate::Compound::Unequality, &x, &y).unwrap();
    assert_eq!(p(Class::Fortran, &rel), "      x /= y");
    assert_eq!(p(Class::Maple, &rel), "x <> y");
}

#[test]
fn fortran_folded_function_precedence() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let float = |text, precision| {
        c.float_mpf(
            bela_mp::mpf::from_str(text, precision, bela_mp::Rnd::Nearest).unwrap(),
            precision,
            false,
        )
    };
    // Float("1.265344399150595") automatically retains 16 decimal
    // significant digits (56 bits), whereas Float("0.5") defaults to 53.
    let argument = c.sub_(
        &float("1.265344399150595", 56),
        &c.mul_(vec![float("0.5", 53), c.special(Special::Pi)]),
    );
    let base = c.func_(Func::Sin, vec![argument]);
    let square = c.pow_unevaluated(&base, &c.int(2)).unwrap();
    assert_eq!(
        p(Class::Fortran, &square),
        "      (-0.30072421433515855d0)**2"
    );
    let mut printer = CodePrinter::with_defaults(Class::Fortran);
    assert_eq!(
        printer
            .parenthesize(&base, crate::display::precedence::POW)
            .unwrap(),
        "(-0.30072421433515855d0)"
    );
    let exponent = c.pow_unevaluated(&c.symbol("x"), &base).unwrap();
    assert_eq!(
        p(Class::Fortran, &exponent),
        "      x**(-0.30072421433515855d0)"
    );
}

#[test]
fn fortran_wrapping() {
    crate::test_support::install_subsystems();
    let long = format!("      x = {}", vec!["y"; 40].join(" + "));
    let wrapped = fortran::format::wrap_fortran(false, vec![long]);
    assert!(wrapped.len() > 1);
    assert!(wrapped.iter().all(|l| l.chars().count() <= 72));
    assert!(wrapped[1].starts_with("     @ "));
}

#[test]
fn splitlines() {
    crate::test_support::install_subsystems();
    assert_eq!(
        doprint::python_splitlines("a\nb\r\nc\n"),
        vec!["a", "b", "c"]
    );
    assert!(doprint::python_splitlines("").is_empty());
}

#[test]
fn python_piecewise_assignment_has_one_outer_statement() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, a, b, condition) = (c.symbol("x"), c.symbol("a"), c.symbol("b"), c.symbol("c"));
    let expression = c.piecewise(
        vec![(&a + &b, condition), (c.zero(), c.boolean(true))],
        true,
    );
    for class in [
        Class::AbstractPython,
        Class::Python,
        Class::SymPy,
        Class::Mpmath,
        Class::Cmath,
        Class::Lambda,
    ] {
        assert_eq!(resolve(class, "Assignment"), Some(Class::AbstractPython));
        let printed = CodePrinter::with_defaults(class)
            .doprint(
                &Item::Expr(expression.clone()),
                Some(&Item::Expr(x.clone())),
            )
            .unwrap();
        assert_eq!(printed, "x = ((a + b) if c else (0))");
    }
    assert_eq!(resolve(Class::NumPy, "Assignment"), Some(Class::Array));
    assert_eq!(resolve(Class::NumExpr, "Assignment"), Some(Class::NumExpr));
    assert_eq!(resolve(Class::Code, "Assignment"), Some(Class::Code));
}

#[test]
fn python_conjugate_uses_the_scalar_protocol() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let expr = c
        .func_unevaluated(Func::Conjugate, std::slice::from_ref(&x))
        .unwrap();
    assert_eq!(p(Class::Python, &expr), "(x).conjugate()");
    assert_eq!(p(Class::Mpmath, &expr), "(x).conjugate()");
    assert_eq!(p(Class::SymPy, &expr), "(x).conjugate()");
    assert_eq!(p(Class::NumPy, &expr), "numpy.conjugate(x)");
}

#[test]
fn printing_api_can_retain_source_module_state() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let expr = c.func(Func::Sin, &[x]).unwrap();
    let item = Item::Expr(expr);
    let (code, state) = api::class_item_with_state(Class::Python, &item, None, &[]).unwrap();
    assert_eq!(
        code,
        api::class_item(Class::Python, &item, None, &[]).unwrap()
    );
    assert_eq!(state.imports, vec![("math".into(), "sin".into())]);
    let settings = [("unknown_option", c.one())];
    let old = api::class_item(Class::Python, &item, None, &settings).unwrap_err();
    let retained = api::class_item_with_state(Class::Python, &item, None, &settings).unwrap_err();
    assert_eq!(old.to_string(), retained.to_string());
}
