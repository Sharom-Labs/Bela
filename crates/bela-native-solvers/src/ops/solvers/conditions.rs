//! The reserved opt-in output for the shared scalar solve operation.
use crate::{Ctx, Items, NativeError, Result, Value};
use std::sync::Arc;
use bela_core::Error;

pub(super) fn requested(c: &Ctx<'_>, flags: &[(String, Value)]) -> Result<bool> {
    let Some((_, options)) = flags.iter().find(|(name, _)| name == "bela") else {
        return Ok(false);
    };
    let invalid = |msg: String| NativeError::Core(Error::Type(msg));
    let Some(Items::Mapping(options)) = c.host.items(options)? else {
        return Err(invalid("bela must be a mapping of options".into()));
    };
    let mut requested = false;
    for (key, value) in options {
        let Some(name) = c.string_value(&key) else {
            return Err(invalid("bela option names must be strings".into()));
        };
        if name != "conditions" {
            return Err(invalid(format!("unknown bela option: {name}")));
        }
        requested = match value {
            Value::Bool(b) => b,
            Value::Foreign(_) if c.host.type_name(&value) == "bool" => c.host.truthy(&value)?,
            _ => return Err(invalid("bela option 'conditions' must be a bool".into())),
        };
    }
    Ok(requested)
}

pub(super) fn output(result: Value, formulas: Vec<bela_core::Expr>) -> Value {
    Value::RuntimeObject(Arc::new(crate::runtime_object::RuntimeObject {
        class: "sympy_bela.solvers.solvers._WithConditions".into(),
        fields: vec![
            ("result".into(), result),
            ("conditions".into(), Value::List(super::exprs(formulas))),
        ],
        text: None,
        original: None,
    }))
}
