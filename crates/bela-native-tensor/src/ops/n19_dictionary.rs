//! Tensor owns construction of the expression dictionary used by sympify.
use crate::Result;
use bela_core::{Context, Expr};
fn construct(ctx: &Context, pairs: Vec<(Expr, Expr)>) -> Result<Expr> {
    Ok(bela_tensor::array::expr::dict(ctx, pairs)?)
}
static DICTIONARY: crate::runtime_services::DictionaryExpression =
    crate::runtime_services::DictionaryExpression { construct };
static SERVICE: crate::registry::Service = crate::registry::Service {
    key: "runtime.dictionary-expression/v1",
    value: &DICTIONARY,
};
static EXTENSION: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSION, }
