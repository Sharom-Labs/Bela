use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

#[test]
fn default_measure_scope_keeps_the_pure_memo_and_restores_on_unwind() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let e = c.symbol("x");
    with_pure_simplify_measure(Rc::new(|_| 123.0), || {
        let memo = pure_simplify_memo().unwrap();
        assert_eq!(c.simplify_measure(&e), 123.0);
        let result = catch_unwind(AssertUnwindSafe(|| {
            bela_core::build_simplify::with_default_simplify_measure(|| {
                assert!(!measure_installed());
                assert!(Rc::ptr_eq(&memo, &pure_simplify_memo().unwrap()));
                assert_eq!(c.simplify_measure(&e), c.count_ops(&e) as f64);
                panic!("restore default measure");
            });
        }));
        assert!(result.is_err());
        assert_eq!(c.simplify_measure(&e), 123.0);
        assert!(Rc::ptr_eq(&memo, &pure_simplify_memo().unwrap()));
    });
    assert!(!host_hooks_installed());
    assert!(pure_simplify_memo().is_none());
}

#[test]
fn owner_capture_restores_nested_ratio_scopes_without_serializing_them() {
    crate::test_support::install_subsystems();
    assert_eq!(ratio_error(), None);
    with_ratio_error(Some("outer".into()), || {
        assert!(!host_hooks_installed());
        let captured = capture().expect("ratio errors are portable state");
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    with_ratio_error(Some("worker".into()), || {
                        let guard = captured.install();
                        assert_eq!(ratio_error().as_deref(), Some("outer"));
                        drop(guard);
                        assert_eq!(ratio_error().as_deref(), Some("worker"));
                    });
                    assert_eq!(ratio_error(), None);
                })
                .join()
                .unwrap();
        });
        assert_eq!(ratio_error().as_deref(), Some("outer"));
        let result = catch_unwind(AssertUnwindSafe(|| {
            with_ratio_error(Some("inner".into()), || panic!("restore ratio"));
        }));
        assert!(result.is_err());
        assert_eq!(ratio_error().as_deref(), Some("outer"));
    });
    assert_eq!(ratio_error(), None);
}

#[test]
fn only_actual_host_scopes_decline_capture() {
    crate::test_support::install_subsystems();
    with_simplify_measure(Rc::new(|_| 1.0), || assert!(capture().is_none()));
    with_keyless_shorter(Rc::new(|_, _| false), || assert!(capture().is_none()));
    with_quantity_simplifier(Rc::new(Clone::clone), || assert!(capture().is_none()));
    with_pure_simplify_measure(Rc::new(|_| 1.0), || {
        assert!(capture().is_none());
        with_default_simplify_measure(|| {
            assert!(pure_simplify_memo().is_some());
            assert!(
                capture().is_some(),
                "the old default scope clears only MEASURE"
            );
        });
    });
    assert!(capture().is_some());
}
