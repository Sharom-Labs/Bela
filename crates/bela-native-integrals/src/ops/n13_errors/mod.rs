//! Existing integral marker/error contracts, owned above native runtime.
use crate::registry::{ErrorRule, RuntimeExtensions};
use crate::{NativeError, Value};
use bela_core::Error;

const RULE: ErrorRule = ErrorRule {
    key: "integrals.legacy_errors",
    classify: |error| {
        let (module, class, message) = match error {
            Error::InvalidArgument(m) if m.starts_with(bela_integrals::meijer::COEFF_EXP_ERROR) => (
                "sympy.integrals.meijerint", "_CoeffExpValueError",
                m[bela_integrals::meijer::COEFF_EXP_ERROR.len()..].to_string(),
            ),
            Error::NotImplemented(m) if m.starts_with(bela_integrals::transforms::TRANSFORM_ERROR) => (
                "sympy.integrals.transforms", "IntegralTransformError",
                m[bela_integrals::transforms::TRANSFORM_ERROR.len()..].to_string(),
            ),
            _ => return None,
        };
        Some(NativeError::Raised {
            module, class, args: vec![Value::str(&message)], message,
        })
    },
};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    error_rules: &[RULE],
    legacy_error_messages: &[|error| match error {
        // The old C message kept the complete engine text for this class,
        // unlike core_exception/Python, which stripped the marker.
        Error::InvalidArgument(m) if m.starts_with(bela_integrals::meijer::COEFF_EXP_ERROR) => {
            Some(error.to_string())
        }
        _ => None,
    }],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
