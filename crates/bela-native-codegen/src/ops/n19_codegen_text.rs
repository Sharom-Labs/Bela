//! Codegen owns its legacy token classifier, including MatrixSolve's matrix head.
use crate::{Result, payload::Render};
use bela_core::Expr;
fn render(expression: &Expr, mode: Render) -> Result<Option<String>> {
    if !bela_codegen::codegen_class(expression).is_some_and(bela_codegen::CodegenClass::is_token)
    {
        return Ok(None);
    }
    Ok(Some(match mode {
        Render::Str => bela_core::display::to_str_checked(expression)?,
        Render::Repr => bela_core::display::srepr(expression),
    }))
}
static CODEGEN_TEXT: crate::runtime_services::ExpressionText =
    crate::runtime_services::ExpressionText {
        selector: crate::runtime_services::TextSelector::Family(bela_core::ext::families::CODEGEN),
        render,
    };
static MATRIX_TEXT: crate::runtime_services::ExpressionText =
    crate::runtime_services::ExpressionText {
        selector: crate::runtime_services::TextSelector::Family(bela_core::ext::families::MAT),
        render,
    };
static CODEGEN_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "runtime.codegen-token-text/v1",
    value: &CODEGEN_TEXT,
};
static MATRIX_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "runtime.codegen-matrix-token-text/v1",
    value: &MATRIX_TEXT,
};
static EXTENSION: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&CODEGEN_SERVICE, &MATRIX_SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSION, }
