//! Tests of the LaTeX printer (the comparisons with SymPy are in
//! `tests/py/printing/latex/test_latex_rust.py`).
use bela_sets::prelude::OrdinalsContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::*;
use crate::{Context, Func};

#[test]
fn latex_basics() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let p = |e: &crate::Expr| to_latex(e);
    assert_eq!(p(&c.add([x.clone(), c.integer(1)]).unwrap()), "x + 1");
    assert_eq!(p(&c.pow(&x, &c.integer(2)).unwrap()), "x^{2}");
    assert_eq!(p(&c.div(&x, &y).unwrap()), r"\frac{x}{y}");
    assert_eq!(p(&c.sqrt(&x).unwrap()), r"\sqrt{x}");
    assert_eq!(
        p(&c.func(Func::Sin, std::slice::from_ref(&x)).unwrap()),
        r"\sin{\left(x \right)}"
    );
    assert_eq!(p(&c.symbol("alpha_1")), r"\alpha_{1}");
    assert_eq!(translate("alphahatdotprime"), r"{\dot{\hat{\alpha}}}'");
    assert_eq!(latex_escape("a_b%"), r"a\_b\%");
}

#[test]
fn held_log_keeps_its_base_and_exponent() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for (base, subscript) in [
        (c.integer(2), "2"),
        (c.integer(10), "{10}"),
        (c.symbol("alpha"), r"{\alpha}"),
        (c.symbol("𝑏"), "𝑏"),
    ] {
        let held = c.func_unevaluated(Func::Log, &[x.clone(), base]).unwrap();
        let tex = format!(r"\log_{subscript}{{\left(x \right)}}");
        assert_eq!(to_latex(&held), tex);
        assert_eq!(
            to_latex(&c.pow(&held, &c.integer(2)).unwrap()),
            format!("{tex}^{{2}}")
        );
        let mut printer = LatexPrinter::new(LatexSettings {
            ln_notation: true,
            ..Default::default()
        });
        assert_eq!(printer.doprint(&held), tex);
    }
}

#[test]
fn ordinal_multipliers_are_on_the_right_and_exponents_are_latex() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    assert_eq!(to_latex(&c.ord0()), "0");
    let power = c.omega_power(&c.integer(2), &c.integer(3)).unwrap();
    assert_eq!(to_latex(&power), r"\omega^{2} 3");
    assert_eq!(
        to_latex(&c.omega_power(&c.zero(), &c.integer(37)).unwrap()),
        "37"
    );
    assert_eq!(
        to_latex(&c.omega_power(&c.omega(), &c.integer(2)).unwrap()),
        r"\omega^{\omega} 2"
    );
    let ordinal = c
        .ordinal_new(vec![
            power,
            c.omega_power(&c.zero(), &c.integer(5)).unwrap(),
        ])
        .unwrap();
    assert_eq!(to_latex(&ordinal), r"\omega^{2} 3 + 5");
}
