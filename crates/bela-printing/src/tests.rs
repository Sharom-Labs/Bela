//! Tests of the str and repr printers.

use super::*;
use crate::number::Float;
use crate::{Context, Func};

#[test]
fn printing() {
    crate::test_support::install_subsystems();
    bela_polys_factor::install();
    bela_polytools::install();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let i = |v| c.integer(v);
    let p = |e: crate::Expr| e.to_string();
    assert_eq!(p(c.add([x.clone(), y.clone()]).unwrap()), "x + y");
    assert_eq!(p(c.sub(&x, &y).unwrap()), "x - y");
    assert_eq!(p(c.add([x.clone(), i(1)]).unwrap()), "x + 1");
    assert_eq!(p(c.neg(&x).unwrap()), "-x");
    assert_eq!(p(c.mul([i(2), x.clone(), y.clone()]).unwrap()), "2*x*y");
    assert_eq!(p(c.pow(&x, &i(2)).unwrap()), "x**2");
    assert_eq!(p(c.pow(&x, &i(-1)).unwrap()), "1/x");
    assert_eq!(p(c.div(&x, &y).unwrap()), "x/y");
    assert_eq!(
        p(c.mul([c.rational(1, 2).unwrap(), x.clone()]).unwrap()),
        "x/2"
    );
    assert_eq!(p(c.sqrt(&x).unwrap()), "sqrt(x)");
    let s = c.add([x.clone(), y.clone()]).unwrap();
    assert_eq!(p(c.mul([i(2), s.clone()]).unwrap()), "2*x + 2*y");
    assert_eq!(
        p(c.mul([i(2), y.clone(), s.clone()]).unwrap()),
        "2*y*(x + y)"
    );
    assert_eq!(p(c.pow(&s, &i(2)).unwrap()), "(x + y)**2");
    assert_eq!(
        p(c.func(Func::Sin, std::slice::from_ref(&x)).unwrap()),
        "sin(x)"
    );
    assert_eq!(p(c.pow(&x, &y).unwrap()), "x**y");
    assert_eq!(p(c.pow(&x, &c.neg(&y).unwrap()).unwrap()), "x**(-y)");
    assert_eq!(
        p(c.pow(&x, &c.rational(-1, 2).unwrap()).unwrap()),
        "1/sqrt(x)"
    );
    assert_eq!(
        p(c.div(&x, &c.pow(&s, &i(2)).unwrap()).unwrap()),
        "x/(x + y)**2"
    );
    assert_eq!(p(c.div(&x, &s).unwrap()), "x/(x + y)");
    assert_eq!(
        p(c.div(&x, &c.mul([y.clone(), s.clone()]).unwrap()).unwrap()),
        "x/(y*(x + y))"
    );
    assert_eq!(
        p(c.pow(&c.mul([x.clone(), y.clone()]).unwrap(), &i(-1))
            .unwrap()),
        "1/(x*y)"
    );
    assert_eq!(p(c.rational(-3, 4).unwrap()), "-3/4");
    let e = c
        .sub(
            &c.func(Func::Cos, std::slice::from_ref(&x)).unwrap(),
            &c.mul([i(2), y.clone()]).unwrap(),
        )
        .unwrap();
    assert_eq!(p(e), "-2*y + cos(x)");
    assert_eq!(p(c.float(2.5)), "2.50000000000000");
    assert_eq!(p(c.mul([c.float(2.5), x.clone()]).unwrap()), "2.5*x");
    assert_eq!(
        srepr(&c.mul([i(-3), x.clone()]).unwrap()),
        "Mul(Integer(-1), Integer(3), Symbol('x'))"
    );
}

#[test]
fn floats() {
    crate::test_support::install_subsystems();
    for (v, s) in [
        (2.5, "2.50000000000000"),
        (0.1, "0.100000000000000"),
        (1e20, "1.00000000000000e+20"),
        (1e-5, "1.00000000000000e-5"),
        (123456.789, "123456.789000000"),
        (1e15, "1.00000000000000e+15"),
        (0.001, "0.00100000000000000"),
        (-2.0, "-2.00000000000000"),
    ] {
        assert_eq!(float_str(&Float::new(v).unwrap(), false), s, "{v}");
    }
    let f = Float::new(-std::f64::consts::FRAC_PI_6).unwrap();
    assert_eq!(
        float_repr(&f),
        "Float('-0.52359877559829893', precision=53)"
    );
    assert_eq!(float_str(&Float::new(2.5).unwrap(), true), "2.5");
}

#[test]
fn split_super_sub() {
    crate::test_support::install_subsystems();
    use super::conventions::split_super_sub as s;
    let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for (text, name, sup, sub) in [
        ("a_x^1", "a", v(&["1"]), v(&["x"])),
        (
            "var_sub1__sup_sub2",
            "var",
            v(&["sup"]),
            v(&["sub1", "sub2"]),
        ),
        ("x12", "x", v(&[]), v(&["12"])),
        ("alpha_1_2", "alpha", v(&[]), v(&["1", "2"])),
        ("x__a__b", "x", v(&["a", "b"]), v(&[])),
        ("x_1^2__3", "x", v(&["2", "3"]), v(&["1"])),
        ("αβ12", "αβ", v(&[]), v(&["12"])),
        ("x1y", "x1y", v(&[]), v(&[])),
        ("__x", "__x", v(&[]), v(&[])),
        ("_", "_", v(&[]), v(&[])),
        ("x^", "x", v(&[""]), v(&[])),
        ("x²3", "x²", v(&[]), v(&["3"])),
        ("a１２", "a", v(&[]), v(&["１２"])),
        ("", "", v(&[]), v(&[])),
    ] {
        assert_eq!(s(text), (name.to_string(), sup, sub), "{text}");
    }
}

#[test]
fn old_order() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let terms = [
        c.integer(3),
        c.pow(&x, &c.integer(3)).unwrap(),
        x.clone(),
        c.mul([c.integer(2), c.pow(&x, &c.integer(2)).unwrap()])
            .unwrap(),
    ];
    let sum = c.add(terms).unwrap();
    let printed: Vec<String> = terms_in_order(&sum, PrintOrder::Old)
        .iter()
        .map(to_str)
        .collect();
    assert_eq!(printed, ["3", "x", "2*x**2", "x**3"]);
}

#[test]
fn held_sum_signs_and_product_precedence_preserve_values() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let x2 = &x * &x;
    let polynomial = &(&c.integer(-2) * &x2) - &(&c.integer(9) * &x) + c.integer(5);
    let held = c.unevaluated_expr(&polynomial).unwrap();
    let expression = &c.one() + &held;
    assert_eq!(expression.to_string(), "1 + (-2*x**2 - 9*x + 5)");
    assert_eq!((&c.one() - &held).to_string(), "1 - (-2*x**2 - 9*x + 5)");
    assert_eq!(c.doit(&expression).unwrap(), &c.one() + &polynomial);
    for value in [c.integer(2), c.integer(-2), x.clone(), x2, polynomial] {
        let held = c.unevaluated_expr(&value).unwrap();
        for coefficient in [-1, -2, 2] {
            let product = &c.integer(coefficient) * &held;
            assert_eq!(precedence::precedence(&product), precedence::MUL);
        }
    }
}

#[test]
fn object_repr_escapes_nonprintable_unicode() {
    let value = pyobj::PyObj::Str("é\u{85}\u{200b}\u{f0000}".to_owned());
    assert_eq!(pyobj::srepr(&value), r"'é\x85\u200b\U000f0000'");
}
