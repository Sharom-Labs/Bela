//! Transport an unsympified value among expression arguments. Runtime hosts
//! retain their existing raw-object codec; native values need no frontend.
use crate::{Host, NativeHost, Value};
use std::sync::OnceLock;
use bela_core::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
use bela_core::{Context, Expr};
struct Raw(Value);
impl OpaqueDef for Raw {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn is_none(&self, _: &Expr) -> bool {
        self.0.is_none()
    }
    fn str(&self, _: &Expr) -> Option<String> {
        NativeHost.to_str(&self.0).ok()
    }
    fn repr(&self, _: &Expr) -> Option<String> {
        NativeHost.repr(&self.0).ok()
    }
    fn python_repr(&self, _: &Expr) -> Option<bela_core::Result<String>> {
        Some(
            NativeHost
                .repr(&self.0)
                .map_err(crate::NativeError::into_core),
        )
    }
    fn free_symbols(&self, _: &Expr) -> Option<Vec<Expr>> {
        Some(vec![])
    }
}
fn class(value: Value) -> bela_core::Result<OpaqueClass> {
    OpaqueClass::new(
        ClassSpec {
            name: "object".into(),
            class_key: (5, 0),
            kind: OpaqueKind::Basic,
            precedence: None,
            given: vec![],
            fact_hooks: 0,
            hooks: hooks::STR | hooks::REPR | hooks::FREE_SYMBOLS,
        },
        Box::new(Raw(value)),
    )
}
#[cfg(test)]
mod tests;

pub(crate) fn hold(ctx: &Context, value: &Value) -> crate::Result<Expr> {
    static NONE: OnceLock<OpaqueClass> = OnceLock::new();
    let class = if value.is_none() {
        NONE.get_or_init(|| class(Value::None).expect("raw None has no assumptions"))
            .clone()
    } else {
        class(value.clone())?
    };
    Ok(ctx.opaque(&class, &[])?)
}
