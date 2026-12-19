use crate::Error;

fn down(n: u32, levels: &mut u32) {
    if n > 0 {
        *levels += 1;
        crate::recursion::nested(|| down(n - 1, levels)).unwrap();
    }
}

#[test]
fn a_caught_panic_leaves_no_pending_error_or_nesting() {
    crate::build::defer_error(Error::Type("stale".into()));
    assert!(std::panic::catch_unwind(super::panic_for_testing).is_err());
    // The bindings' panic hook calls this on the panicking thread.
    super::recover_after_panic();
    assert!(crate::take_deferred_error().is_none());
    assert!(crate::build::func::take_eval_error().is_none());
    // The nesting unwound with the panic: the full depth is available.
    let mut levels = 0;
    down(crate::recursion::MAX_DEPTH, &mut levels);
    assert_eq!(levels, crate::recursion::MAX_DEPTH);
}
