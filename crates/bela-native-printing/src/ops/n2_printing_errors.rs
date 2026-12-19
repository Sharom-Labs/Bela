//! Existing printing exception markers, contributed without runtime importing
//! the area. Classification does not replace or stringify Foreign transport.
use crate::registry::{ErrorRule, RuntimeExtensions};
use crate::{NativeError, Value};
use bela_core::Error;
fn packet(error: &Error) -> Option<NativeError> {
    let (class, message) = match error {
        Error::InvalidArgument(m) if m.starts_with(bela_code_printing::code::api::ASSIGNMENT_ERROR) => {
            (
                "AssignmentError",
                m[bela_code_printing::code::api::ASSIGNMENT_ERROR.len()..].to_string(),
            )
        }
        // `fdiff` of an argument number the function has no derivative in.
        Error::NotImplemented(m)
            if m.starts_with(bela_code_printing::code::api::PRINT_METHOD_NOT_IMPLEMENTED) =>
        {
            (
                "PrintMethodNotImplementedError",
                m[bela_code_printing::code::api::PRINT_METHOD_NOT_IMPLEMENTED.len()..].to_string(),
            )
        }
        _ => return None,
    };
    Some(NativeError::Raised {
        module: "sympy.printing.codeprinter",
        class,
        args: vec![Value::str(&message)],
        message,
    })
}
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    error_rules: &[ErrorRule {
        key: "printing.legacy_errors",
        classify: packet,
    }],
    // prep-N8: extend the existing owner bundle without reordering bundles.
    printing: Some(super::printing::runtime_doprint),
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
