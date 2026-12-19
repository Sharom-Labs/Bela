use super::*;

#[test]
fn positive_polynomial_precheck_only_returns_the_existing_fallback_answer() {
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Positive, true)]).unwrap();
    let mut affirmative = 0;
    for degree in [1, 2, 8, 32, 64, 76] {
        let terms = (0..=degree)
            .map(|i| c.mul_(vec![c.int(i + 1), c.pow_(&x, &c.int(i))]))
            .collect();
        let e = c.add_(terms);
        assert!(native_positive_terms(&e));
        let fallback = add_pos_neg(&e, sympy_args_iter(&e), true);
        // Core-only contexts can retain unknown intermediate facts; the
        // production shortcut must decline rather than strengthen those.
        affirmative += usize::from(fallback == Some(true));
        let original = if monotonic_says(&e, Fact::ExtendedPositive, true) {
            Some(true)
        } else {
            add_pos_neg(&e, sympy_args_iter(&e), true)
        };
        assert_eq!(add(&e, Fact::ExtendedPositive), Some(original));
        if fallback == Some(true) {
            assert_eq!(original, Some(true));
        }
        // Direct handler calls do not install the answer into the root's KB;
        // a recursive query can remain unknown, but must never prove zero.
        assert_ne!(ask(&e, Fact::Zero), Some(true));
    }
    assert!(affirmative > 0);
}

#[test]
fn positive_polynomial_precheck_declines_unknown_signs_and_held_boundaries() {
    let c = Context::new();
    let x = c.symbol("x");
    let p = c.symbol_with("p", &[(Fact::Positive, true)]).unwrap();
    for term in [
        x.clone(),
        c.int(0),
        c.int(-1),
        c.special(Special::Infinity),
        c.special(Special::NaN),
        c.func_(Func::Sin, vec![p.clone()]),
        c.pow_(&p, &c.int(257)),
    ] {
        let held = c.raw_add(vec![c.one(), term]);
        assert!(
            !native_positive_terms(&held),
            "{}",
            crate::display::srepr(&held)
        );
    }
    let negative = c.add_(vec![c.int(-1), c.neg_(&p)]);
    assert!(!native_positive_terms(&negative));
    assert_eq!(ask(&negative, Fact::ExtendedPositive), Some(false));
}
