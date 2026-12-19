//! Existing geometry exception markers, contributed without runtime importing
//! the area. Classification does not replace or stringify Foreign transport.
use crate::registry::{ErrorRule, RuntimeExtensions};
use crate::{NativeError, Value};
use bela_core::Error;
fn packet(error: &Error) -> Option<NativeError> {
    let (class, message) = match error {
        Error::InvalidArgument(m) if m.starts_with(bela_geometry::GEOMETRY_ERROR) => (
            "GeometryError",
            m[bela_geometry::GEOMETRY_ERROR.len()..].to_string(),
        ),
        Error::InvalidArgument(m) if m.starts_with(bela_geometry::UNDECIDABLE) => (
            "Undecidable",
            m[bela_geometry::UNDECIDABLE.len()..].to_string(),
        ),
        _ => return None,
    };
    Some(NativeError::Raised {
        module: "sympy.geometry.exceptions",
        class,
        args: vec![Value::str(&message)],
        message,
    })
}
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    error_rules: &[ErrorRule {
        key: "geometry.legacy_errors",
        classify: packet,
    }],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
