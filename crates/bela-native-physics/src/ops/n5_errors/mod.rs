//! Physics error metadata and legacy C text, without a runtime engine import.
use crate::registry::{ErrorRule, RuntimeExtensions};
use crate::{NativeError, Value};
use bela_core::Error;

const RULE: ErrorRule = ErrorRule {
    key: "physics.legacy_exceptions",
    classify: |error| {
        if let Some(sq) = bela_physics::secondquant::sq_exception(error) {
            let message = sq.message();
            return Some(NativeError::Raised {
                module: "sympy.physics.secondquant",
                class: sq.class_name(),
                args: vec![Value::str(&message)],
                message,
            });
        }
        let q = bela_physics::quantum::q_exception(error)?;
        let (module, class) = match q.kind {
            bela_physics::quantum::QErrorKind::QuantumError => (
                "sympy.physics.quantum.qexpr", "QuantumError"
            ),
            bela_physics::quantum::QErrorKind::HilbertSpaceError => (
                "sympy.physics.quantum.hilbert", "HilbertSpaceError"
            ),
        };
        Some(NativeError::Raised {
            module, class, args: vec![Value::str(&q.message)], message: q.message.clone(),
        })
    },
};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    error_rules: &[RULE],
    legacy_error_messages: &[|error| match error {
        // Only secondquant used its canonical message in the former C arm.
        // Quantum exceptions kept the complete underlying Foreign text.
        Error::Foreign(_) if bela_physics::quantum::q_exception(error).is_some() => {
            Some(error.to_string())
        }
        _ => None,
    }],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
