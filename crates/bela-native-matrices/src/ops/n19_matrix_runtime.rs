//! Matrix-owned expression iteration and late legacy text selection.
use crate::{Result, Value};
use bela_core::Expr;
fn iterator(expression: &Expr) -> Result<Option<Value>> {
    if !bela_matrices::expressions::is_explicit(expression) {
        return Ok(None);
    }
    let matrix = bela_core::matrix_node::to_matrix(expression)?;
    let mut items = matrix.data.into_iter();
    Ok(Some(Value::iter(move || Ok(items.next().map(Value::Expr)))))
}
static ITERATION: crate::runtime_services::ExpressionIteration =
    crate::runtime_services::ExpressionIteration {
        iterable: bela_matrices::is_matrix,
        iterator,
    };
static ITERATION_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "runtime.expression-iteration/v1",
    value: &ITERATION,
};
static TEXT: crate::runtime_services::ExpressionText = crate::runtime_services::ExpressionText {
    selector: crate::runtime_services::TextSelector::OpaqueShape("Permutation", 1),
    render: |expression, mode| {
        if bela_matrices::expressions::permutation::array_form(expression).is_none() {
            return Ok(None);
        }
        Ok(Some(match mode {
            crate::payload::Render::Str => bela_core::display::to_str_checked(expression)?,
            crate::payload::Render::Repr => bela_core::display::srepr(expression),
        }))
    },
};
static TEXT_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "runtime.permutation-text/v1",
    value: &TEXT,
};
static EXTENSION: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&ITERATION_SERVICE, &TEXT_SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSION, }
