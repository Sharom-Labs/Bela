//! Retained logical parents of compound domain snapshots.
//!
//! The mathematical definition is immutable; its source parent is an ordinary
//! traced Value, not an adapter reference or an entry in a strong global map.
//! Immutable domain metadata retains its exact source parent in both adapters.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Op, Ty, pos};
use crate::payload::{
    Attempt, CapabilityRequest, CapabilitySpec, Exposure, Payload, PayloadSpec, PayloadType,
    Render, ValueProtocols,
};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_polys::domain::Dom;
use bela_polytools::prelude::DomainsContext as _;

pub struct CompoundDomain {
    pub definition: Dom,
    pub parent: Value,
}
fn data(payload: &Payload) -> &CompoundDomain {
    DOMAIN.borrow(payload).expect("compound domain descriptor")
}
fn text(payload: &Payload, mode: Render) -> Result<String> {
    let definition = Value::Domain(data(payload).definition.clone());
    match mode {
        Render::Str => definition.py_str(),
        Render::Repr => definition.py_repr(),
    }
}
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: |p| {
        Value::Domain(data(p).definition.clone())
            .builtin_type_name()
            .unwrap()
    },
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 13,
    render: |p, _, mode| text(p, mode),
    to_expr: |_, _| Ok(None),
    truth: Some(|_, _| Ok(true)),
    hash: Some(|p, c| {
        c.host
            .hash_value(&Value::Domain(data(p).definition.clone()))
    }),
    compare: Some(|p, c, other, op| {
        let Some(other) = definition(other) else {
            return Ok(Attempt::Declined);
        };
        let operator = match op {
            crate::payload::CompareOp::Eq => "==",
            crate::payload::CompareOp::Ne => "!=",
            crate::payload::CompareOp::Lt => "<",
            crate::payload::CompareOp::Le => "<=",
            crate::payload::CompareOp::Gt => ">",
            crate::payload::CompareOp::Ge => ">=",
        };
        c.host
            .rich_compare(
                operator,
                &Value::Domain(data(p).definition.clone()),
                &Value::Domain(other.clone()),
            )
            .map(Attempt::Handled)
    }),
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: Some(|p, c, name| {
        let data = data(p);
        let value = attribute(c, &data.definition, &data.parent, name)?.ok_or_else(|| {
            bela_core::Error::Attribute(format!(
                "'{}' object has no attribute '{name}'",
                Value::Domain(data.definition.clone())
                    .builtin_type_name()
                    .unwrap(),
            ))
        })?;
        // An escaping method must retain this carrier, not only its immutable
        // mathematical definition, after the caller releases the domain.
        Ok(Attempt::Handled(
            if let Some((domain, op)) = crate::object::callable::of(&value)
                && crate::models::transport::domain(&domain).is_some()
            {
                crate::object::callable::bound(Value::Payload(p.clone()), op)
            } else {
                value
            },
        ))
    }),
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};
pub static DOMAIN: PayloadType<CompoundDomain> = PayloadType::new(PayloadSpec {
    fallible_conversion: false,
    stream: None,
    legacy_type_name: |p| Some((PROTOCOLS.type_name)(p)),
    key: "polys.CompoundDomainSnapshot",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_mro: Some(|p| crate::object::value::mro(&Value::Domain(data(p).definition.clone()))),
    legacy_render: text,
    debug: |p, f| {
        f.debug_struct("CompoundDomainSnapshot")
            .field("definition", &data(p).definition)
            .finish_non_exhaustive()
    },
    legacy_expr: |_| None,
    legacy_truth: Some(|_| Ok(true)),
    context: |_, _| Ok(()),
    // A logical source parent may own runtime data. Do not infer independence
    // merely because its immutable mathematical projection is runtime-free.
    runtime_free: |_| false,
    trace_unique: |p, visit| visit(&data(p).parent),
    clear_unique: None,
});

/// The logical-parent attribute, shared by native metadata and adapter views.
pub fn parent_attribute(definition: &Dom, parent: &Value, name: &str) -> Option<Value> {
    match (definition, name) {
        (Dom::Poly(_), "ring") | (Dom::Frac(_), "field") => Some(parent.clone()),
        _ => None,
    }
}

/// Shared native/view attribute policy. Mutable parent properties are read
/// from their actual owner; immutable domain metadata keeps its legacy reader.
pub fn attribute(
    c: &Ctx<'_>,
    definition: &Dom,
    parent: &Value,
    name: &str,
) -> Result<Option<Value>> {
    if let Some(value) = parent_attribute(definition, parent, name) {
        return Ok(Some(value));
    }
    if name == "tp" {
        let spec = match definition {
            Dom::Poly(_) => &super::sparse_element_general14::CLASS,
            Dom::Frac(_) => &super::fraction_element_general14::CLASS,
            _ => return Ok(None),
        };
        return crate::object::base::global_value(
            c,
            spec.module,
            spec.name,
            Value::ClassIdentity(spec.identity()),
        )
        .map(Some);
    }
    if matches!(name, "dtype" | "zero" | "one" | "order" | "gens") {
        return crate::object::attr::get(c, parent, name).map(Some);
    }
    crate::object::value::attribute(c, &Value::Domain(definition.clone()), name)
}

pub fn value(definition: Dom, parent: Value) -> Result<Value> {
    if !matches!(definition, Dom::Poly(_) | Dom::Frac(_)) {
        return Err(bela_core::Error::Type("expected a compound domain".into()).into());
    }
    Ok(DOMAIN.value(Arc::new(CompoundDomain { definition, parent })))
}

/// Retain only actual source-family instances of the requested parent kind.
/// Constructor options are checked here, not in either adapter.
pub fn from_parent(
    c: &Ctx<'_>,
    parent: &Value,
    field: bool,
    symbols: &Value,
    order: &Value,
) -> Result<Option<Value>> {
    if !c.host.same_object(symbols, &Value::None) || !c.host.same_object(order, &Value::None) {
        return Ok(None);
    }
    let shared = match parent {
        Value::Shared(parent) => Some(parent.clone()),
        _ => c.host.general_instance(parent)?,
    };
    let Some(shared) = shared else {
        return Ok(None);
    };
    let parent = Value::Shared(shared);
    let Some(state) = crate::object::instance::of(&parent) else {
        return Ok(None);
    };
    let expected = if field {
        &super::field_general14::CLASS
    } else {
        &super::ring_general14::CLASS
    };
    if !crate::object::class::mro(crate::object::instance::spec(&state)?)
        .any(|spec| std::ptr::eq(spec, expected))
    {
        return Ok(None);
    }
    let Some((ring, actual_field)) = c.poly_ring(&parent)? else {
        return Ok(None);
    };
    if actual_field != field {
        return Ok(None);
    }
    value(crate::runtime::context::ring_domain(&ring, field), parent).map(Some)
}

/// Codec initializer consumes the constructor's original argument containers;
/// adapters do not select its positional/keyword arguments.
pub static INITIALIZER: Op = Op::function(
    "_compound_domain_initializer",
    "sympy_bela._runtime.po3.compound_domain_initializer",
    &[
        pos("kind", Ty::Str),
        pos("args", Ty::Any),
        pos("kwargs", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let kind = c.host.to_str(&a.value(0))?;
        let field = match kind.as_str() {
            "Poly" => false,
            "Frac" => true,
            _ => return Ok(Value::None),
        };
        let args = a.value(1);
        let mut kwargs = a.value(2);
        // A wire dictionary is a value snapshot, not a live dict owner.
        // Materialize only that native transport representation; runtime
        // kwargs must retain their own get() and callback behavior.
        if !c.host.exports_containers() && matches!(kwargs, Value::Dict(_)) {
            kwargs =
                crate::object::construct::construct_like(c, &kwargs, vec![kwargs.clone()], vec![])?;
        }
        let length = c.host.sequence_len(&args)?;
        let argument = |index: usize, name: &str| -> Result<Value> {
            if index < length {
                c.host.sequence_item(&args, index)
            } else if c.host.same_object(&kwargs, &Value::None) {
                Ok(Value::None)
            } else {
                crate::object::attr::call(c, &kwargs, "get", vec![Value::str(name), Value::None])
            }
        };
        let parent = argument(
            0,
            if field {
                "domain_or_field"
            } else {
                "domain_or_ring"
            },
        )?;
        let symbols = argument(1, "symbols")?;
        let order = argument(2, "order")?;
        Ok(from_parent(c, &parent, field, &symbols, &order)?.unwrap_or(Value::None))
    },
)
.borrow_objects();

/// Passive domain transport: no coercion callbacks or ring reinterpretation.
pub fn definition(value: &Value) -> Option<&Dom> {
    match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let domain = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Some(domain)
        }
        value => DOMAIN.get(value).map(|data| &data.definition),
    }
}

/// Shared implementation of the existing C domain-element text constructor.
pub static ELEMENT_FROM_TEXT: Op = Op::function(
    "_domain_element_from_text",
    "sympy_bela._runtime.po3.domain_element_from_text",
    &[pos("domain", Ty::Any), pos("text", Ty::Str)],
    Ty::Any,
    |c, a| {
        let input = a.value(0);
        let domain = definition(&input)
            .ok_or_else(|| bela_core::Error::InvalidArgument("not a domain".into()))?;
        let Value::Str(text) = a.value(1) else {
            return Err(bela_core::Error::Type("expected str".into()).into());
        };
        let expression = bela_parsing::sympy::parse_expr(c.core, &text)
            .map_err(|error| crate::error::owner_error("parsing.error/v1", error))?;
        let coefficient = c.core.domain_from_sympy(&expression, domain)?;
        crate::elements::publication::leaf(c, Value::element(domain, coefficient))
    },
);
crate::register_ops! { ELEMENT_FROM_TEXT, INITIALIZER }

pub static SNAPSHOT: CapabilitySpec = CapabilitySpec {
    key: "polys.compound_domain_snapshot",
    native: |_, value, _| {
        Ok(match DOMAIN.get(value) {
            Some(data) => Attempt::Handled(Value::Domain(data.definition.clone())),
            None => Attempt::Declined,
        })
    },
};
pub fn snapshot(c: &Ctx<'_>, value: &Value) -> Result<Option<Dom>> {
    match c.host.capability(
        c.core,
        value,
        CapabilityRequest {
            spec: &SNAPSHOT,
            arguments: &[],
        },
    )? {
        Attempt::Declined => Ok(None),
        Attempt::Handled(Value::Payload(__n16_payload_0))
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let domain = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(Some(domain.clone()))
        }
        Attempt::Handled(_) => {
            Err(bela_core::Error::Type("invalid compound domain snapshot reply".into()).into())
        }
    }
}

static EXTENSIONS: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    payloads: &[DOMAIN.descriptor()],
    capabilities: &[&SNAPSHOT],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
