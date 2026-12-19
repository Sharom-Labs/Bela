use super::*;

#[test]
fn samples_drain_caught_construction_errors() {
    crate::test_support::install_subsystems();
    for eval_slot in [false, true] {
        let result = sample(|| {
            let error = Error::ZeroDivision("failed trial".into());
            if eval_slot {
                crate::build::func::raise_eval(error);
            } else {
                crate::build::defer_error(error);
            }
            Ok(42)
        });
        assert!(matches!(result, Err(Error::ZeroDivision(_))));
        assert!(crate::build::take_deferred_error().is_none());
        assert!(crate::build::func::take_eval_error().is_none());
    }
}

#[test]
fn samples_preserve_enclosing_errors() {
    crate::test_support::install_subsystems();
    crate::build::defer_error(Error::Type("enclosing deferred".into()));
    crate::build::func::raise_eval(Error::Type("enclosing eval".into()));
    let result = sample(|| {
        crate::build::defer_error(Error::ZeroDivision("failed trial".into()));
        Err::<(), _>(Error::Unsupported("failed trial".into()))
    });
    assert!(matches!(result, Err(Error::Unsupported(_))));
    assert!(matches!(crate::build::take_deferred_error(),
            Some(Error::Type(message)) if message == "enclosing deferred"));
    assert!(matches!(crate::build::func::take_eval_error(),
            Some(Error::Type(message)) if message == "enclosing eval"));
}
