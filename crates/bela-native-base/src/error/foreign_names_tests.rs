use super::*;
use std::any::Any;
use std::fmt;
use bela_core::foreign::{ExceptionKind, ForeignError, ForeignException};

#[derive(Debug)]
struct Named(String);
impl fmt::Display for Named {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("callback payload")
    }
}
impl ForeignException for Named {
    fn kind(&self) -> ExceptionKind {
        ExceptionKind::Type
    }
    fn class_name(&self) -> Option<&str> {
        Some(&self.0)
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn owned_callback_name_survives_core_and_matrix_error_transport() {
    let foreign = ForeignError::new(Named(String::from("CallerTypeError")));
    let error = NativeError::Core(Error::Foreign(foreign.clone()));
    assert_eq!(exception_class(&error), Some("CallerTypeError"));
    assert_eq!(error_message(&error), "callback payload");
    let matrix = NativeError::Core(Error::Foreign(foreign));
    assert_eq!(exception_class(&matrix), Some("CallerTypeError"));
}
