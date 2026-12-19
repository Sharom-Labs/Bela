//! Interrupted key computations must never enter the per-node cache.
use super::*;
use crate::{Context, Error};
use std::cell::Cell;

#[test]
fn sort_key_cache_excludes_both_error_channels() {
    for evaluation in [false, true] {
        let c = Context::new();
        let e = c.symbol("x");
        let calls = Cell::new(0);
        let failed = e.sort_key_cached(|| {
            calls.set(calls.get() + 1);
            let error = Error::Type("interrupted key".into());
            if evaluation {
                crate::build::func::raise_eval(error);
            } else {
                crate::build::defer_error(error);
            }
            Key::Int(1)
        });
        assert_eq!(failed, Key::Int(1));
        assert!(matches!(
            crate::build::take_pending_error(),
            Some(Error::Type(_) | Error::RelationalTruth(_))
        ));
        for _ in 0..2 {
            let key = e.sort_key_cached(|| {
                calls.set(calls.get() + 1);
                Key::Int(2)
            });
            assert_eq!(key, Key::Int(2));
        }
        assert_eq!(calls.get(), 2);
        assert!(crate::build::take_pending_error().is_none());
    }
}

#[test]
fn numeric_sorting_preserves_an_enclosing_evaluation_error() {
    let c = Context::new();
    let e = c.raw_add(vec![c.pi_(), c.int(1)]);
    crate::build::func::raise_eval(Error::Type("enclosing failure".into()));
    ordered_terms(&e);
    assert!(
        matches!(crate::build::take_pending_error(), Some(Error::Type(message))
        if message == "enclosing failure")
    );
    assert!(crate::build::take_pending_error().is_none());
}

#[test]
fn interrupted_argument_order_is_owned_and_not_cached() {
    let c = Context::new();
    let e = c.raw_add(vec![c.symbol("x"), c.symbol("y")]);
    let first = e.sympy_order(|| {
        crate::build::defer_error(Error::Type("interrupted comparison".into()));
        vec![1, 0].into_boxed_slice()
    });
    assert_eq!(first.as_ref(), &[1, 0]);
    assert!(matches!(
        crate::build::take_pending_error(),
        Some(Error::Type(_) | Error::RelationalTruth(_))
    ));
    let second = e.sympy_order(|| vec![0, 1].into_boxed_slice());
    assert_eq!(second.as_ref(), &[0, 1]);
    let cached = e.sympy_order(|| panic!("the successful order is cached"));
    assert_eq!(cached.as_ref(), &[0, 1]);
}

#[test]
fn nan_sort_key_does_not_legalize_numeric_nan_comparisons() {
    let c = Context::new();
    assert_eq!(
        sort_key(&c.special(Special::NaN)),
        sort_key(&c.special(Special::NegativeInfinity))
    );
    assert!(crate::build::take_pending_error().is_none());
    num_cmp(&Coeff::NaN, &Coeff::Num(Number::one()));
    assert!(matches!(
        crate::build::take_pending_error(),
        Some(Error::Type(message)) if message == "Invalid NaN comparison"
    ));
}
