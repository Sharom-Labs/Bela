//! `operator.attrgetter` values (object-L, G23).
use crate::shared::Shared;
use crate::{Ctx, Result, Value};

/// `operator.attrgetter(*names)` as a value (G23; AssocOpDispatcher's
/// `_handlergetter`): the attribute names are fixed at construction (a
/// later rebinding of the source attribute changes nothing). Natively a
/// call reads each dotted name with [`super::attr::get`]; copies and
/// pickles reconstruct a distinct getter with the same names, as
/// CPython's `attrgetter.__reduce__`; export builds the runtime's own
/// `operator.attrgetter`.
#[derive(Clone)]
pub struct AttrGetter {
    pub names: Vec<std::sync::Arc<str>>,
}

static ATTRGETTER_PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "object",
    repr: Some(|object, _| {
        let names = attrgetter_of(&Value::Shared(object.clone())).expect("attrgetter");
        let quoted: Vec<String> = names
            .iter()
            .map(|n| bela_core::display::strings::py_str_repr(n))
            .collect();
        Ok(format!("operator.attrgetter({})", quoted.join(", ")))
    }),
    ..crate::protocols::Protocols::EMPTY
};

/// `operator.attrgetter(*names)` natively: every name must be a string.
pub fn attrgetter(c: &Ctx<'_>, args: &[Value]) -> Result<Value> {
    if args.is_empty() {
        return Err(bela_core::Error::Type("attrgetter expected 1 argument, got 0".into()).into());
    }
    let mut names = Vec::with_capacity(args.len());
    for a in args {
        let Value::Str(s) = a else {
            return Err(bela_core::Error::Type(format!(
                "attribute name must be a string, not '{}'",
                c.host.type_name(a)
            ))
            .into());
        };
        names.push(s.clone());
    }
    Ok(attrgetter_value(names))
}

/// A new getter of `names` (validated).
pub fn attrgetter_value(names: Vec<std::sync::Arc<str>>) -> Value {
    Value::Shared(
        Shared::with_protocols(
            "operator.attrgetter",
            &ATTRGETTER_PROTOCOLS,
            AttrGetter { names },
        )
        .object(),
    )
}

/// The names of an attrgetter value.
pub fn attrgetter_of(value: &Value) -> Option<Vec<std::sync::Arc<str>>> {
    let Value::Shared(object) = value else {
        return None;
    };
    let state = object.typed::<AttrGetter>()?;
    Some(state.lock().ok()?.names.clone())
}

pub fn call(
    c: &Ctx<'_>,
    names: &[std::sync::Arc<str>],
    args: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Value> {
    if !kwargs.is_empty() {
        return Err(
            bela_core::Error::Type("attrgetter() takes no keyword arguments".into()).into(),
        );
    }
    let [obj] = args else {
        return Err(bela_core::Error::Type(format!(
            "attrgetter expected 1 argument, got {}",
            args.len()
        ))
        .into());
    };
    let read = |name: &str| -> Result<Value> {
        let mut v = obj.clone();
        for part in name.split('.') {
            v = super::attr::get(c, &v, part)?;
        }
        Ok(v)
    };
    match names {
        [one] => read(one),
        many => Ok(Value::Tuple(
            many.iter().map(|n| read(n)).collect::<Result<_>>()?,
        )),
    }
}
