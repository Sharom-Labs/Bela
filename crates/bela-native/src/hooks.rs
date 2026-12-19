//! Link-time hooks: the base crate declares these statics, the facade (which
//! sees every operation crate) defines them.

include!(concat!(
    env!("OUT_DIR"),
    "/registered_runtime_extensions.rs"
));
static REGISTRY: crate::registry::NativeRegistry = crate::registry::NativeRegistry {
    operations: crate::ops::TABLE,
    extensions: EXTENSIONS,
    runtime_object_repr_groups: RUNTIME_OBJECT_REPR_GROUPS,
};
#[unsafe(export_name = "bela_native_op_table")]
pub static OP_TABLE: &crate::registry::NativeRegistry = &REGISTRY;

include!(concat!(env!("OUT_DIR"), "/registered_classes.rs"));

use bela_core::{Context, Expr};

use crate::{Ctx, NativeError, NativeHost, legacy};

/// Run a shared operation for the expression parser. `None` means unknown name.
pub fn parser_call(
    c: &Context,
    name: &str,
    args: &[Expr],
    kwargs: &[(&str, Expr)],
) -> Option<bela_core::Result<Option<Expr>>> {
    let alias = legacy::op(name);
    let (op, implicit_class) = match alias.or_else(|| crate::find(name)) {
        Some(op) => (op, false),
        None => (
            crate::find(&format!("{name}.__new__")).filter(|op| op.name.ends_with(".__new__"))?,
            true,
        ),
    };
    let ctx = Ctx::new(c, &NativeHost);
    let result = || {
        let (mut positional, keywords) = if alias.is_some() || implicit_class {
            legacy::routed_arguments(&ctx, name, op, args, kwargs)?
        } else {
            legacy::descriptor_arguments(&ctx, op, args, kwargs)?
        };
        if implicit_class {
            positional[0] = crate::Value::Class(name.into());
        }
        let bound = crate::bind(op, positional, keywords)?;
        let value = op.run(&ctx, &bound)?;
        let value = crate::ops::slim_po3_boundary::result(&ctx, value)?;
        legacy::result(c, value)
    };
    Some(result().map_err(NativeError::into_core))
}
