//! Existing solvers exception markers, contributed without runtime importing
//! the area. Classification does not replace or stringify Foreign transport.
use crate::registry::{ErrorRule, RuntimeExtensions};
use crate::{NativeError, Value};
use bela_core::Error;
fn packet(error: &Error) -> Option<NativeError> {
    let (class, message) = match error {
        Error::InvalidArgument(m) if m.starts_with("UnboundedLPError: ") => (
            "UnboundedLPError",
            m["UnboundedLPError: ".len()..].to_string(),
        ),
        Error::InvalidArgument(m) if m.starts_with("InfeasibleLPError: ") => (
            "InfeasibleLPError",
            m["InfeasibleLPError: ".len()..].to_string(),
        ),
        Error::InvalidArgument(m) if m.starts_with("ODEOrderError: ") => {
            ("ODEOrderError", m[15..].to_string())
        }
        Error::InvalidArgument(m) if m.starts_with("ODENonlinearError: ") => {
            ("ODENonlinearError", m[19..].to_string())
        }
        Error::InvalidArgument(m) if m.starts_with(bela_solvers::NONLINEAR_ERROR) => (
            "NonlinearError",
            m[bela_solvers::NONLINEAR_ERROR.len()..].to_string(),
        ),
        _ => return None,
    };
    Some(NativeError::Raised {
        module: "sympy.solvers.ode.systems",
        class,
        args: vec![Value::str(&message)],
        message,
    })
}
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    error_rules: &[ErrorRule {
        key: "solvers.legacy_errors",
        classify: packet,
    }],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
