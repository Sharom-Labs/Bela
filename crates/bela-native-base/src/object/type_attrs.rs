//! The data descriptors of `type` on a native class with no installed
//! runtime class (contract A7.7, G5/G1 residue): `Cls.__dict__ = x`
//! and the other standard type attributes keep CPython's errors instead of
//! landing in the class namespace. With a runtime the class object's own
//! metaclass setter runs, so this is only the runtime-free path.
use crate::{Ctx, Result, Value};
use bela_core::Error;

const NOT_WRITABLE: &[&str] = &["__dict__", "__mro__", "__text_signature__"];
const READONLY: &[&str] = &[
    "__base__",
    "__basicsize__",
    "__itemsize__",
    "__flags__",
    "__weakrefoffset__",
    "__dictoffset__",
];
const UNDELETABLE: &[&str] = &[
    "__name__",
    "__qualname__",
    "__module__",
    "__doc__",
    "__bases__",
    "__type_params__",
];

fn fixed(name: &str) -> Option<crate::NativeError> {
    if NOT_WRITABLE.contains(&name) {
        return Some(
            Error::Attribute(format!(
                "attribute '{name}' of 'type' objects is not writable"
            ))
            .into(),
        );
    }
    READONLY
        .contains(&name)
        .then(|| Error::Attribute("readonly attribute".into()).into())
}

/// `type.__setattr__(cls, name, value)` checks, before the namespace write.
/// Ok(()) when the write belongs in the class namespace.
pub fn check_set(c: &Ctx<'_>, class: &str, name: &str, value: &Value) -> Result<()> {
    if let Some(e) = fixed(name) {
        return Err(e);
    }
    let unsupported = || -> crate::NativeError {
        Error::Unsupported(format!(
            "assigning {class}.{name} of a native class without a Python runtime"
        ))
        .into()
    };
    match name {
        "__name__" | "__qualname__" => {
            if matches!(value, Value::Str(_)) {
                return Err(unsupported());
            }
            Err(Error::Type(format!(
                "can only assign string to {class}.{name}, not '{}'",
                c.host.type_name(value)
            ))
            .into())
        }
        "__bases__" => {
            if matches!(value, Value::Tuple(_)) {
                return Err(unsupported());
            }
            Err(Error::Type(format!(
                "can only assign tuple to {class}.__bases__, not {}",
                c.host.type_name(value)
            ))
            .into())
        }
        "__class__" => {
            if matches!(value, Value::ClassIdentity(_) | Value::Class(_)) {
                return Err(unsupported());
            }
            Err(Error::Type(format!(
                "__class__ must be set to a class, not '{}' object",
                c.host.type_name(value)
            ))
            .into())
        }
        _ => Ok(()),
    }
}

/// `type.__delattr__(cls, name)` checks, before the namespace deletion.
pub fn check_del(class: &str, name: &str) -> Result<()> {
    if let Some(e) = fixed(name) {
        return Err(e);
    }
    if UNDELETABLE.contains(&name) {
        return Err(Error::Type(format!(
            "cannot delete '{name}' attribute of immutable type '{class}'"
        ))
        .into());
    }
    Ok(())
}
