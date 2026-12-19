//! Matrix error classification/argument policy, extracted from native-base.
use bela_core::matrix_data::MatrixError;
use bela_native_base::error::core_class;
use bela_native_base::{NativeError, Value};
pub fn matrix_message(e: &MatrixError) -> String {
    match e {
        MatrixError::Value(m) => bela_core::cpython::value_message(m),
        MatrixError::NonSquare(m)
        | MatrixError::Shape(m)
        | MatrixError::NonInvertible(m)
        | MatrixError::Type(m)
        | MatrixError::Index(m)
        | MatrixError::NonPositiveDefinite(m)
        | MatrixError::Matrix(m)
        | MatrixError::NotImplemented(m)
        | MatrixError::PrecisionExhausted(m) => m.clone(),
        MatrixError::Core(e) => e.to_string(),
    }
}
pub fn matrix_exception_class(e: &MatrixError) -> &str {
    match e {
        MatrixError::Core(e) => core_class(e).unwrap_or("ValueError"),
        e => packet_class(e),
    }
}
fn packet_class(e: &MatrixError) -> &'static str {
    match e {
        MatrixError::NonSquare(_) => "NonSquareMatrixError",
        MatrixError::Shape(_) => "ShapeError",
        MatrixError::NonInvertible(_) => "NonInvertibleMatrixError",
        MatrixError::Value(_) => "ValueError",
        MatrixError::Type(_) => "TypeError",
        MatrixError::Index(_) => "IndexError",
        MatrixError::NonPositiveDefinite(_) => "NonPositiveDefiniteMatrixError",
        MatrixError::Matrix(_) => "MatrixError",
        MatrixError::NotImplemented(_) => "NotImplementedError",
        MatrixError::PrecisionExhausted(_) => "PrecisionExhausted",
        MatrixError::Core(_) => unreachable!("matched above"),
    }
}
/// Preserve the old native packet and prefer a deferred callback exception
/// only when the embedding runtime restores the exception, not during a kernel.
pub fn error(error: MatrixError) -> NativeError {
    let MatrixError::Core(core) = &error else {
        let message = matrix_message(&error);
        let class = packet_class(&error);
        let module = match class {
            "TypeError" | "ValueError" | "IndexError" | "NotImplementedError" => "builtins",
            "PrecisionExhausted" => "sympy_bela.core.evalf",
            _ => "sympy_bela.matrices.exceptions",
        };
        // The legacy Python restorer calls matrix exception classes without
        // arguments for an empty message; builtins retain one empty string.
        let args = if module != "builtins" && message.is_empty() {
            vec![]
        } else {
            vec![Value::str(&message)]
        };
        return bela_native_base::error::deferred(
            NativeError::Raised {
                module,
                class,
                args,
                message,
            },
            error,
        );
    };
    NativeError::Core(core.clone())
}
pub fn source(error: &NativeError) -> Option<&MatrixError> {
    bela_native_base::error::deferred_ref(error)?.source()
}
pub const RULE: bela_native_base::registry::ErrorRule = bela_native_base::registry::ErrorRule {
    key: "matrix.error-packet",
    classify: |e| {
        bela_native_base::error::transport_ref(e)
            .and_then(|e| e.downcast_ref::<MatrixError>())
            .map(|e| error(e.clone()))
    },
};
