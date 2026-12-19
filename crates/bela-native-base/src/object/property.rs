//! Class-level views of declared native properties and their accessors.
//! These values retain the authoritative descriptor kernels, not a copy of
//! the property's implementation or a lookup through an instance override.
use super::class::Property;
use crate::{Ctx, Result, Value, shared::Shared};
use bela_core::Error;

struct Descriptor(&'static Property);
struct Accessor {
    property: &'static Property,
    setter: bool,
}

#[derive(Clone)]
struct Views {
    descriptor: Value,
    getter: Value,
    setter: Value,
}

fn views(property: &'static Property) -> Views {
    use std::{
        collections::BTreeMap,
        sync::{Mutex, OnceLock},
    };
    // Only static descriptor metadata is interned; no instance, context or
    // runtime object can escape into this class-level identity cache.
    static VIEWS: OnceLock<Mutex<BTreeMap<usize, Views>>> = OnceLock::new();
    let mut cache = VIEWS
        .get_or_init(Default::default)
        .lock()
        .expect("property metadata cache");
    cache
        .entry(std::ptr::from_ref(property) as usize)
        .or_insert_with(|| Views {
            descriptor: Value::Shared(Shared::new("property", Descriptor(property)).object()),
            getter: Value::Shared(
                Shared::new(
                    "function",
                    Accessor {
                        property,
                        setter: false,
                    },
                )
                .object(),
            ),
            setter: if property.set.is_some() {
                Value::Shared(
                    Shared::new(
                        "function",
                        Accessor {
                            property,
                            setter: true,
                        },
                    )
                    .object(),
                )
            } else {
                Value::None
            },
        })
        .clone()
}

pub fn descriptor(property: &'static Property) -> Value {
    views(property).descriptor
}

pub fn is_accessor(value: &Value) -> bool {
    matches!(value, Value::Shared(object) if object.typed::<Accessor>().is_some())
}

pub fn attribute(value: &Value, name: &str) -> Option<Result<Value>> {
    let Value::Shared(object) = value else {
        return None;
    };
    let state = object.typed::<Descriptor>()?;
    let property = match state.lock() {
        Ok(state) => state.0,
        Err(_) => return Some(Err(super::poisoned("property"))),
    };
    match name {
        "fget" => Some(Ok(views(property).getter)),
        "fset" => Some(Ok(views(property).setter)),
        _ => None,
    }
}

pub fn call(
    c: &Ctx<'_>,
    value: &Value,
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Option<Result<Value>> {
    let Value::Shared(object) = value else {
        return None;
    };
    let state = object.typed::<Accessor>()?;
    let (property, setter) = match state.lock() {
        Ok(state) => (state.property, state.setter),
        Err(_) => return Some(Err(super::poisoned("property accessor"))),
    };
    Some((|| {
        let expected = if setter { 2 } else { 1 };
        if !kwargs.is_empty() || args.len() != expected {
            return Err(Error::Type(format!(
                "native property accessor requires {expected} positional arguments"
            ))
            .into());
        }
        if setter {
            property.set.expect("setter accessor")(c, &args[0], args[1].clone())?;
            Ok(Value::None)
        } else {
            (property.get)(c, &args[0])
        }
    })())
}

#[cfg(test)]
#[path = "property/tests.rs"]
mod tests;
