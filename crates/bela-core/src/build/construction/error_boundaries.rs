//! Error-channel ownership at external boundaries.

use super::{defer_error, func, take_pending_error};
use crate::Error;

#[test]
fn function_error_is_drained_at_result_boundary() {
    assert!(take_pending_error().is_none());
    func::raise_eval(Error::Type("function failure".into()));
    assert!(matches!(take_pending_error(), Some(Error::Type(message))
        if message == "function failure"));
    assert!(take_pending_error().is_none());
}

#[test]
fn boundary_keeps_prior_deferred_error_and_drains_both_slots() {
    assert!(take_pending_error().is_none());
    defer_error(Error::Type("first failure".into()));
    func::raise_eval(Error::ZeroDivision("later failure".into()));
    assert!(matches!(take_pending_error(), Some(Error::Type(message))
        if message == "first failure"));
    assert!(take_pending_error().is_none());
}
