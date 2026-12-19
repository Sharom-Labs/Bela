//! Tests of the pretty printer's layout engine and symbols.

use super::stringpict::{Part, Pict, next, stack};
use super::symbology::{line_width, pretty_symbol, set_use_unicode, vobj};

/// Runs `f` with the global Unicode flag set to `flag` (one test at a
/// time).
fn with_unicode<R>(flag: bool, f: impl FnOnce() -> R) -> R {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let prev = set_use_unicode(flag);
    let r = f();
    set_use_unicode(prev);
    r
}

#[test]
fn next_lines_up_baselines() {
    crate::test_support::install_subsystems();
    let a = Pict::new("10", 0);
    let b = Pict::new("1\r-\r2", 1);
    let (s, base) = next(&[Part::Pict(&a), Part::Str(" + "), Part::Pict(&b)]);
    assert_eq!(s, "     1\n10 + -\n     2");
    assert_eq!(base, 1);
}

#[test]
fn stack_centers_and_draws_lines() {
    crate::test_support::install_subsystems();
    let a = Pict::new("x+3", 0);
    let (s, base) = with_unicode(false, || {
        stack(&[Part::Pict(&a), Part::Line, Part::Str("3")])
    });
    assert_eq!(s, "x+3\n---\n 3 ");
    assert_eq!(base, 1);
}

#[test]
fn empty_lines_collapse_like_python() {
    crate::test_support::install_subsystems();
    // '\n'.join(['', '']) splits back into one line.
    let p = Pict::new("\n", 0);
    assert_eq!(p.picture, vec![String::new()]);
}

#[test]
fn symbols_in_unicode_and_ascii() {
    crate::test_support::install_subsystems();
    with_unicode(true, || {
        assert_eq!(pretty_symbol("alpha_1", false), "\u{3b1}\u{2081}");
        assert_eq!(pretty_symbol("xdot", false), "x\u{307}");
        assert_eq!(vobj("(", 3).unwrap(), "\u{239b}\n\u{239c}\n\u{239d}");
    });
    with_unicode(false, || {
        assert_eq!(pretty_symbol("alpha_1", false), "alpha_1");
        assert_eq!(vobj("(", 1).unwrap(), "(");
    });
    assert_eq!(line_width("x\u{307}"), 1);
}

#[test]
fn held_display_signs_preserve_sum_and_product_grouping() {
    crate::test_support::install_subsystems();
    with_unicode(true, || {
        use crate::Context;
        use crate::{latex, pretty};
        let c = Context::new();
        let x = c.symbol("x");
        let polynomial = &(&c.integer(-2) * &(&x * &x)) - &(&c.integer(9) * &x) + c.integer(5);
        let held = c.unevaluated_expr(&polynomial).unwrap();
        assert_eq!(
            latex::to_latex(&(&c.one() - &held)),
            r"1 - \left(- 2 x^{2} - 9 x + 5\right)"
        );
        let negative = c.unevaluated_expr(&c.neg_(&x)).unwrap();
        let product = &c.integer(2) * &negative;
        assert_eq!(latex::to_latex(&product), r"2 \left(- x\right)");
        let mut p = pretty::PrettyPrinter::new(pretty::PrettySettings {
            use_unicode: Some(true),
            ..Default::default()
        });
        assert_eq!(p.doprint(&product).joined(), "2⋅(-x)");
        assert_eq!(
            p.doprint(&(&c.one() + &held)).joined(),
            "    ⎛     2          ⎞\n1 + ⎝- 2⋅x  - 9⋅x + 5⎠"
        );
    });
}
