use crate::{Host, NativeHost};

#[test]
fn native_generator_error_transport_classifies_and_wraps_stop_iteration() {
    let cause = bela_core::Error::StopIteration.into();
    assert!(NativeHost.is_stop_iteration(&cause));
    let error = NativeHost
        .runtime_error_with_cause("generator raised StopIteration", cause)
        .unwrap();
    assert_eq!(crate::exception_class(&error), Some("RuntimeError"));
    assert_eq!(
        crate::error_message(&error),
        "generator raised StopIteration"
    );
    assert!(!NativeHost.is_stop_iteration(&error));
}
