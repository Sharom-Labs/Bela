//! Shared numerical value metadata needed by physics call sites.
//! Class storage still uses the general object model; this is an existing
//! mathematical predicate, not a profile or a frontend fallback.
use crate::object::value::ValueAttrs;
use crate::{Ctx, Result, Value};

pub static EXPR: ValueAttrs = ValueAttrs {
    class: "Expr",
    attrs: &[
        ("is_number", is_number),
        ("is_negative", is_negative),
        ("is_zero", is_zero),
        ("evalf", evalf),
        ("n", evalf),
        ("_evalf", |_, value| {
            Ok(crate::object::callable::bound(
                value.clone(),
                &crate::ops::evalf_mixin10::EVALFMIXIN_EVALF,
            ))
        }),
    ],
};
crate::register_value_attrs! { EXPR, }

/// EvalfMixin is not part of the printing MRO used for value lookup. Bind
/// its existing table descriptor, including the source's `n = evalf` alias.
pub fn evalf(_c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(crate::object::callable::bound(
        value.clone(),
        &crate::ops::basic::EVALF,
    ))
}

pub fn is_number(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(Value::Bool(bela_core::assume::is_number(&c.basic(value)?)))
}

/// Ordinary Expr assumption metadata, also used by Quaternion's scalar tests.
pub fn is_zero(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(
        match bela_core::assume::ask(&c.basic(value)?, bela_core::assume::Fact::Zero) {
            Some(v) => Value::Bool(v),
            None => Value::None,
        },
    )
}

pub fn is_negative(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(
        match bela_core::assume::ask(&c.basic(value)?, bela_core::assume::Fact::Negative) {
            Some(v) => Value::Bool(v),
            None => Value::None,
        },
    )
}
