use super::*;
use bela_mp::mpf as mp;

#[test]
fn ordinary_runtime_text_is_not_configuration_error_identity() {
    let error = Error::Runtime("uninstalled kernel hook: user-provided text".into());
    defer_error(error.clone());
    assert!(crate::ext::required::checked(()).is_ok());
    assert_eq!(take_algorithm_error(), Some(error.clone()));
    assert!(take_pending_error().is_none());
    defer_error(error.clone());
    assert_eq!(take_deferred_error(), Some(error));
    assert!(take_deferred_error().is_none());
}

#[test]
fn missing_owner_is_sticky_until_the_external_boundary() {
    let error = crate::ext::required::missing("test-owner", "protocol fixture");
    assert_eq!(take_algorithm_error(), Some(error.clone()));
    assert_eq!(take_deferred_error(), Some(error.clone()));
    assert_eq!(crate::ext::required::checked(()), Err(error.clone()));
    assert_eq!(take_pending_error(), Some(error));
    assert!(take_pending_error().is_none());
}

#[test]
fn numeric_and_symbolic_errors_preserve_first_failure_and_recover() {
    let make_numeric_failure = || {
        let exp = bela_mp::exponent::Exponent::from(bela_mp::int::Int::from(10).pow(1084));
        let big = mp::Mpf::new(0, 1.into(), exp, 1);
        mp::mpf_add(&big, &mp::Mpf::one(), 0, mp::Rnd::Nearest);
    };
    assert_eq!(take_deferred_error(), None);
    make_numeric_failure();
    defer_error(Error::Type("secondary".into()));
    assert!(matches!(take_deferred_error(), Some(Error::Overflow(_))));
    assert_eq!(take_deferred_error(), None);
    defer_error(Error::Type("first".into()));
    make_numeric_failure();
    assert_eq!(take_deferred_error(), Some(Error::Type("first".into())));
    assert_eq!(take_deferred_error(), None);
    make_numeric_failure();
    clear_pending_errors();
    assert!(!deferred_error_pending());
}
