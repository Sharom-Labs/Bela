//! Source type labels used by legacy representation casts. A qualified type
//! name is runtime metadata, not an overridable `__qualname__` attribute lookup.
use crate::payload::{Attempt, CapabilityRequest, CapabilitySpec};
use crate::{Ctx, NativeError, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// Retain a source module once, before running user callbacks. Native calls
/// need no runtime namespace; this projection is transport metadata only.
pub static MODULE: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_module",
    native: |c, _, _| {
        Ok(if c.host.exports_containers() {
            Attempt::Declined
        } else {
            Attempt::Handled(Value::None)
        })
    },
};
pub fn module(c: &Ctx<'_>, name: &str) -> Result<Option<Value>> {
    match c.host.capability(
        c.core,
        &Value::str(name),
        CapabilityRequest {
            spec: &MODULE,
            arguments: &[],
        },
    )? {
        Attempt::Handled(Value::None) => Ok(None),
        Attempt::Handled(value) => Ok(Some(value)),
        _ => Err(Error::Type("invalid module projection reply".into()).into()),
    }
}

/// Source `import module; module.name`, without turning repeated imports
/// across callbacks into a cached namespace. The native fallback is unchanged.
pub fn global_value(c: &Ctx<'_>, name: &str, field: &str, native: Value) -> Result<Value> {
    if let Some(module) = module(c, name)? {
        crate::object::attr::get(c, &module, field)
    } else {
        crate::object::base::global_value(c, name, field, native)
    }
}

/// Materialize the canonical source list with the existing owned-list codec
/// when no runtime exists, rather than calling a Python builtin placeholder.
pub fn construct(
    c: &Ctx<'_>,
    class: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    if !c.host.exports_containers() && matches!(class, Value::Builtin("list")) {
        let items = match args.first() {
            Some(value) => crate::object::iter::items(c, value)?,
            None => vec![],
        };
        return crate::object::copy::adopt_snapshot(c, Value::List(items));
    }
    if !c.host.exports_containers() && matches!(class, Value::Builtin("dict")) && args.is_empty() {
        let dictionary = crate::object::dict::new(crate::object::dict::Flavor::Dict);
        for (key, value) in kwargs {
            crate::object::dict::set_item(c, &dictionary, Value::str(&key), value)?;
        }
        return Ok(Value::Shared(dictionary.object()));
    }
    crate::object::base::construct(c, class, args, kwargs)
}

pub static TYPE_LABEL: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_type_label",
    native: |c, value, _| {
        Ok(match value {
            Value::Foreign(_) => Attempt::Declined,
            _ => Attempt::Handled(Value::str(&c.host.type_name(value))),
        })
    },
};
pub static OBJECTS: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_objects",
    native: |c, value, _| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        Ok(Attempt::Handled(Value::List(crate::object::iter::items(
            c, value,
        )?)))
    },
};
pub fn objects(c: &Ctx<'_>, value: &Value, parameter: &str) -> Result<Vec<Value>> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &OBJECTS,
            arguments: &[Value::str(parameter)],
        },
    )? {
        Attempt::Handled(Value::List(values)) => Ok(values),
        _ => Err(Error::Type("invalid object sequence projection reply".into()).into()),
    }
}

pub static OF_TYPE: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_element_type",
    native: |c, value, arguments| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        let Some(domain) = arguments
            .first()
            .and_then(bela_native_polys::models::transport::domain)
        else {
            return Ok(Attempt::Declined);
        };
        Ok(Attempt::Handled(Value::Bool(crate::elements::of_type(
            c, domain, value,
        )?)))
    },
};
pub fn of_type(c: &Ctx<'_>, value: &Value, domain: &bela_polys::domain::Dom) -> Result<bool> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &OF_TYPE,
            arguments: &[Value::Domain(domain.clone())],
        },
    )? {
        Attempt::Handled(Value::Bool(value)) => Ok(value),
        _ => Err(Error::Type("invalid element type projection reply".into()).into()),
    }
}

pub static PUBLISH: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.publish_value",
    native: |c, value, _| {
        Ok(if c.host.exports_containers() {
            Attempt::Declined
        } else {
            Attempt::Handled(value.clone())
        })
    },
};
/// Materialize a source codec result at the original observable publication point.
pub fn publish(c: &Ctx<'_>, value: Value) -> Result<Value> {
    match c.host.capability(
        c.core,
        &value,
        CapabilityRequest {
            spec: &PUBLISH,
            arguments: &[],
        },
    )? {
        Attempt::Handled(value) => Ok(value),
        _ => Err(Error::Type("invalid publication reply".into()).into()),
    }
}

pub static PAIR: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_pair",
    native: |c, value, _| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        Ok(Attempt::Handled(Value::Tuple(
            super::slim_po4_matrix_input::tuple_pair(c, value)?.to_vec(),
        )))
    },
};
pub fn pair(c: &Ctx<'_>, value: &Value) -> Result<[Value; 2]> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &PAIR,
            arguments: &[],
        },
    )? {
        Attempt::Handled(value) => super::slim_po4_matrix_input::tuple_pair(c, &value),
        _ => Err(Error::Type("invalid pair projection reply".into()).into()),
    }
}

pub static PAIRS: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_pairs",
    native: |c, value, _| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        let mut result = Vec::new();
        for value in crate::object::iter::items(c, value)? {
            result.push(Value::Tuple(
                super::slim_po4_matrix_input::tuple_pair(c, &value)?.to_vec(),
            ));
        }
        Ok(Attempt::Handled(Value::List(result)))
    },
};
pub fn pairs(c: &Ctx<'_>, value: &Value) -> Result<Vec<(Value, Value)>> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &PAIRS,
            arguments: &[],
        },
    )? {
        Attempt::Handled(Value::List(values)) => values
            .iter()
            .map(|v| {
                let [a, b] = super::slim_po4_matrix_input::tuple_pair(c, v)?;
                Ok((a, b))
            })
            .collect(),
        _ => Err(Error::Type("invalid pairs projection reply".into()).into()),
    }
}

pub static SHAPE: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_shape",
    native: |c, value, _| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        let (rows, cols) = super::slim_po4_matrix_input::native_shape(c, value)?;
        Ok(Attempt::Handled(Value::Tuple(vec![
            Value::int_u64(rows as u64),
            Value::int_u64(cols as u64),
        ])))
    },
};
pub fn shape(c: &Ctx<'_>, value: &Value) -> Result<(usize, usize)> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &SHAPE,
            arguments: &[],
        },
    )? {
        Attempt::Handled(value) => super::slim_po4_matrix_input::native_shape(c, &value),
        _ => Err(Error::Type("invalid shape projection reply".into()).into()),
    }
}

pub static INTEGER: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_integer",
    native: |c, value, _| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        Ok(Attempt::Handled(Value::Int(c.host.index_integer(value)?)))
    },
};
pub fn integer(c: &Ctx<'_>, value: &Value, parameter: &str) -> Result<num_bigint::BigInt> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &INTEGER,
            arguments: &[Value::str(parameter)],
        },
    )? {
        Attempt::Handled(Value::Int(value)) => Ok(value.to_big()),
        _ => Err(Error::Type("invalid integer projection reply".into()).into()),
    }
}

pub static UNSIGNED: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_usize",
    native: |c, value, _| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        Ok(Attempt::Handled(Value::int_u64(
            super::slim_po4_matrix_input::dimension(c, value)? as u64,
        )))
    },
};
pub fn unsigned(c: &Ctx<'_>, value: &Value, parameter: &str) -> Result<usize> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &UNSIGNED,
            arguments: &[Value::str(parameter)],
        },
    )? {
        Attempt::Handled(value) => super::slim_po4_matrix_input::dimension(c, &value),
        _ => Err(Error::Type("invalid unsigned projection reply".into()).into()),
    }
}
pub static UNSIGNED_VECTOR: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_usize_vector",
    native: |c, value, _| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        let values = crate::object::iter::items(c, value)?
            .iter()
            .map(|v| {
                super::slim_po4_matrix_input::dimension(c, v).map(|n| Value::int_u64(n as u64))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Attempt::Handled(Value::List(values)))
    },
};
pub fn unsigned_vector(c: &Ctx<'_>, value: &Value) -> Result<Vec<usize>> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &UNSIGNED_VECTOR,
            arguments: &[],
        },
    )? {
        Attempt::Handled(Value::List(values)) => values
            .iter()
            .map(|v| super::slim_po4_matrix_input::dimension(c, v))
            .collect(),
        _ => Err(Error::Type("invalid unsigned-vector projection reply".into()).into()),
    }
}

pub static BASIC: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_basic",
    native: |c, value, _| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        Ok(Attempt::Handled(Value::Bool(
            c.host.basic_expr(value)?.is_some() || crate::object::instance::basic(value).is_some(),
        )))
    },
};
pub fn is_basic(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &BASIC,
            arguments: &[],
        },
    )? {
        Attempt::Handled(Value::Bool(value)) => Ok(value),
        _ => Err(Error::Type("invalid Basic projection reply".into()).into()),
    }
}
pub static SIGNED: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_i64",
    native: |c, value, _| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        let value = c
            .host
            .index_integer(value)?
            .to_i64()
            .ok_or_else(|| Error::Overflow("int too big to convert".into()))?;
        Ok(Attempt::Handled(Value::int(value)))
    },
};
pub fn signed(c: &Ctx<'_>, value: &Value) -> Result<i64> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &SIGNED,
            arguments: &[],
        },
    )? {
        Attempt::Handled(Value::Int(value)) => value
            .to_i64()
            .ok_or_else(|| Error::Overflow("int too big to convert".into()).into()),
        _ => Err(Error::Type("invalid signed-integer projection reply".into()).into()),
    }
}

pub static BOOL: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_bool",
    native: |c, value, _| {
        Ok(match value {
            Value::Bool(_) => Attempt::Handled(value.clone()),
            _ if c.host.exports_containers() => Attempt::Declined,
            Value::Foreign(_) => Attempt::Declined,
            _ => return Err(cast_error(c, value, "bool")),
        })
    },
};

pub fn boolean(c: &Ctx<'_>, value: &Value, parameter: &str) -> Result<bool> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &BOOL,
            arguments: &[Value::str(parameter)],
        },
    )? {
        Attempt::Handled(Value::Bool(value)) => Ok(value),
        _ => Err(Error::Type("invalid boolean projection reply".into()).into()),
    }
}

pub static VIEW_CLASS: CapabilitySpec = CapabilitySpec {
    key: "polys.po4.source_view_class",
    native: |c, _, arguments| {
        if c.host.exports_containers() {
            return Ok(Attempt::Declined);
        }
        let Some(Value::Str(name)) = arguments.first() else {
            return Ok(Attempt::Declined);
        };
        let value = match name.as_ref() {
            "list" => Value::Builtin("list"),
            "tuple" => Value::Builtin("tuple"),
            "dict" => Value::Builtin("dict"),
            "object" => Value::Builtin("object"),
            "DDM" => Value::ClassIdentity(crate::ops::polys::ddm_object10::CLASS.identity()),
            "DomainMatrix" => Value::ClassIdentity(crate::ops::polys_dm_apply75::CLASS.identity()),
            _ => return Ok(Attempt::Declined),
        };
        Ok(Attempt::Handled(value))
    },
};

pub fn view_class(c: &Ctx<'_>, name: &str) -> Result<Value> {
    match c.host.capability(
        c.core,
        &Value::None,
        CapabilityRequest {
            spec: &VIEW_CLASS,
            arguments: &[Value::str(name)],
        },
    )? {
        Attempt::Handled(value) => Ok(value),
        Attempt::Declined => Err(Error::Type(format!("missing source class {name}")).into()),
    }
}

pub fn builtin(c: &Ctx<'_>, value: &Value, kind: &str) -> Result<bool> {
    if !c.host.exports_containers()
        && let Some(base) = crate::object::instance::base(value)?
    {
        return c.host.builtin_type_is(&base, kind, false);
    }
    c.host.builtin_type_is(value, kind, false)
}

pub fn cast_error(c: &Ctx<'_>, value: &Value, expected: &str) -> NativeError {
    if c.host.same_object(value, &Value::None) {
        return Error::Type(format!("'None' is not an instance of '{expected}'")).into();
    }
    let label = match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &TYPE_LABEL,
            arguments: &[],
        },
    ) {
        Ok(Attempt::Handled(Value::Str(label))) => label.to_string(),
        _ => "<failed to extract type name>".into(),
    };
    Error::Type(format!(
        "'{label}' object is not an instance of '{expected}'"
    ))
    .into()
}
