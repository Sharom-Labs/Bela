//! Publish legacy mathematical transports as the coupled source family.
//! Both adapters use this policy; neither chooses a parent or a constructor.
use super::slim_po3_publish::{definition_parent, source_instance};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::{collections::HashMap, sync::Arc};
use bela_polys::{
    domain::{Coef, Dom},
    rings::PolyRing,
};

/// The complete class-family registration is the switch, not a runtime mode.
pub fn active() -> bool {
    !crate::ops::polys::ring_general14::REGISTERED_CLASSES.is_empty()
}

fn snapshot(value: &Value) -> bool {
    match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let element = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            matches!(element.dom, Dom::Poly(_) | Dom::Frac(_))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, (_, _))) =>
        {
            let (_, _) = crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        Value::Shared(object) => {
            object
                .typed::<crate::ops::polys::parents::Parent>()
                .is_some()
                || object
                    .typed::<crate::ops::polys::element_state::Owner>()
                    .is_some()
        }
        Value::Tuple(values) | Value::List(values) => values.iter().any(snapshot),
        Value::Dict(values) => values
            .iter()
            .any(|(key, value)| snapshot(key) || snapshot(value)),
        _ => false,
    }
}

/// Decode only the source element family; arbitrary objects must retain their
/// existing conversion path and must not gain new callbacks from this bridge.
pub fn source_element(c: &Ctx<'_>, value: &Value) -> Result<Option<(Dom, Coef)>> {
    Ok(source_element_owned(c, value)?.map(|value| match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let element = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            (element.dom.clone(), element.coef.clone())
        }
        _ => unreachable!("source coefficient projection"),
    }))
}

pub fn source_element_owned(c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
    let Some(shared) = c.host.general_instance(value)? else {
        return Ok(None);
    };
    let value = Value::Shared(shared);
    let Some(state) = crate::object::instance::of(&value) else {
        return Ok(None);
    };
    let spec = crate::object::instance::spec(&state)?;
    let family = crate::object::class::mro(spec).any(|spec| {
        std::ptr::eq(spec, &crate::ops::polys::sparse_element_general14::CLASS)
            || std::ptr::eq(spec, &crate::ops::polys::fraction_element_general14::CLASS)
    });
    if !family {
        return Ok(None);
    }
    if let Some(value) = crate::ops::polys::sparse_element_general14::snapshot_owned(c, &value)? {
        return Ok(Some(value));
    }
    crate::ops::polys::fraction_element_general14::snapshot_owned(c, &value)
}

/// Cheap guard for the Python codec, including callback argument conversion.
#[inline]
pub fn needed(value: &Value) -> bool {
    // Only these variants can contain a transport handled by snapshot().
    // Keep the negative scalar/expression guard inline in adapter codecs;
    // ordinary calls must not enter the recursive publication walker.
    if !matches!(
        value,
        Value::Payload(_) | Value::Shared(_) | Value::Tuple(_) | Value::List(_) | Value::Dict(_)
    ) {
        return false;
    }
    active() && snapshot(value)
}

pub fn result(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if !needed(&value) {
        return Ok(value);
    }
    source_result(c, value)
}

/// Mechanical domain codecs retain the same source parent policy as element
/// publication, without exposing an internal mathematical snapshot as state.
pub fn compound_domain(
    c: &Ctx<'_>,
    definition: &Dom,
) -> Result<Option<Arc<crate::ops::polys::compound_domain_owned::CompoundDomain>>> {
    if !active() {
        return Ok(None);
    }
    let (ring, field) = match definition {
        Dom::Poly(ring) => (ring, false),
        Dom::Frac(ring) => (ring, true),
        _ => return Ok(None),
    };
    let parent = definition_parent(c, ring, field)?;
    Ok(Some(Arc::new(
        crate::ops::polys::compound_domain_owned::CompoundDomain {
            definition: definition.clone(),
            parent,
        },
    )))
}

/// Definition-only domains need no mutable parent until a parent-backed
/// attribute is requested. This is also the codec's materialization policy;
/// adapters must not choose mathematical parent fields themselves.
pub fn compound_domain_attribute_owner(
    c: &Ctx<'_>,
    definition: &Dom,
    name: &str,
) -> Result<Option<Arc<crate::ops::polys::compound_domain_owned::CompoundDomain>>> {
    if !needs_compound_domain_attribute(definition, name) {
        return Ok(None);
    }
    compound_domain(c, definition)
}

/// Definition-only preflight; constructing an evaluation context is unnecessary
/// for scalar domains and names which cannot require a logical source parent.
pub fn needs_compound_domain_attribute(definition: &Dom, name: &str) -> bool {
    let parent_name = match definition {
        Dom::Poly(_) => "ring",
        Dom::Frac(_) => "field",
        _ => return false,
    };
    name == parent_name || matches!(name, "tp" | "dtype" | "zero" | "one" | "order" | "gens")
}

/// Prepare the immutable mathematical leaves of a detached table operation.
/// Source views may have Hosted stores; snapshot them while the runtime is
/// attached, before another thread can mutate the canonical dictionary. Opaque
/// caller objects remain opaque and therefore keep the attached execution path.
pub fn detached_arguments(c: &Ctx<'_>, arguments: &crate::Args) -> Result<crate::Args> {
    fn project(c: &Ctx<'_>, value: &Value) -> Result<Value> {
        if let Some(element) = source_element_owned(c, value)? {
            return Ok(element);
        }
        Ok(match value {
            Value::Tuple(values) => Value::Tuple(
                values
                    .iter()
                    .map(|v| project(c, v))
                    .collect::<Result<_>>()?,
            ),
            Value::List(values) => Value::List(
                values
                    .iter()
                    .map(|v| project(c, v))
                    .collect::<Result<_>>()?,
            ),
            _ => value.clone(),
        })
    }
    arguments.try_map_values(|value| project(c, value))
}

/// Also usable by source-only tests before the public family switch.
pub fn source_result(c: &Ctx<'_>, value: Value) -> Result<Value> {
    project(c, value, &mut Memo::default())
}

#[derive(Default)]
struct Memo {
    parents: HashMap<(usize, u8), (Arc<PolyRing>, Value)>,
    elements: HashMap<usize, (Arc<crate::Element>, Value)>,
    owned_elements: HashMap<usize, (crate::shared::SharedObject, Value)>,
    puiseux: HashMap<usize, (Arc<crate::ops::polys::ring_series::PuiseuxValue>, Value)>,
}

impl Memo {
    fn parent(&mut self, c: &Ctx<'_>, ring: &Arc<PolyRing>, kind: u8) -> Result<Value> {
        let key = (Arc::as_ptr(ring) as usize, kind);
        if let Some((_, source)) = self.parents.get(&key) {
            return Ok(source.clone());
        }
        let source = if kind < 2 {
            definition_parent(c, ring, kind == 1)?
        } else {
            let spec = &super::slim_po3_puiseux_state::RING_CLASS;
            let class = base::global_value(
                c,
                spec.module,
                spec.name,
                Value::ClassIdentity(spec.identity()),
            )?;
            let symbols = Value::Tuple(
                ring.symbols
                    .iter()
                    .map(|generator| Value::Expr(bela_polytools::bridge::gen_expr(generator)))
                    .collect(),
            );
            base::construct(
                c,
                &class,
                vec![symbols, Value::Domain(ring.dom.clone())],
                vec![],
            )?
        };
        // Retain the input allocation until this publication transaction ends:
        // reentrant constructors must not recycle an identity-map key.
        self.parents.insert(key, (ring.clone(), source.clone()));
        Ok(source)
    }
}

fn polynomial(c: &Ctx<'_>, parent: &Value, coefficient: &Coef) -> Result<Value> {
    if let Coef::Poly(poly) = coefficient
        && poly.ring.dom == Dom::ZZ
        && let Some(result) = c.host.owner_service(
            &super::slim_po3_assembly::SPARSE_INTEGER,
            &[
                parent.clone(),
                Value::element(&Dom::Poly(poly.ring.clone()), coefficient.clone()),
            ],
        )
    {
        let result = result?;
        if !matches!(result, Value::None) {
            return Ok(result);
        }
    }
    attr::call(
        c,
        parent,
        "dtype",
        vec![crate::elements::publication::polynomial_entries(
            coefficient,
        )?],
    )
}

fn fraction(c: &Ctx<'_>, parent: &Value, coefficient: &Coef) -> Result<Value> {
    let (numerator, denominator) = match coefficient {
        Coef::Frac(value) => (
            Coef::Poly(Arc::new(value.numer.clone())),
            Coef::Poly(Arc::new(value.denom.clone())),
        ),
        Coef::BigFrac(value) => (
            Coef::BigPoly(Arc::new(value.numer.clone())),
            Coef::BigPoly(Arc::new(value.denom.clone())),
        ),
        _ => return Err(bela_core::Error::Type("expected a fraction coefficient".into()).into()),
    };
    let ring = attr::get(c, parent, "ring")?;
    let numerator = polynomial(c, &ring, &numerator)?;
    let denominator = polynomial(c, &ring, &denominator)?;
    attr::call(c, parent, "dtype", vec![numerator, denominator])
}

fn project(c: &Ctx<'_>, value: Value, memo: &mut Memo) -> Result<Value> {
    match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let element = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(element.dom, Dom::Poly(_) | Dom::Frac(_))
                } =>
        {
            let element = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                let identity = Arc::as_ptr(&element) as usize;
                if let Some((_, source)) = memo.elements.get(&identity) {
                    return Ok(source.clone());
                }
                let captured = match &element.parent {
                    Some(parent) => {
                        let parent = Value::Shared(parent.clone());
                        source_instance(c, &parent)?.then_some(parent)
                    }
                    None => None,
                };
                let parent = if let Some(parent) = captured {
                    parent
                } else {
                    match &element.dom {
                        Dom::Poly(ring) => memo.parent(c, ring, 0)?,
                        Dom::Frac(ring) => memo.parent(c, ring, 1)?,
                        _ => unreachable!(),
                    }
                };
                let source = match &element.dom {
                    Dom::Poly(_) => polynomial(c, &parent, &element.coef)?,
                    Dom::Frac(_) => fraction(c, &parent, &element.coef)?,
                    _ => unreachable!(),
                };
                memo.elements
                    .insert(identity, (element.clone(), source.clone()));
                Ok(source)
            }
        }
        Value::Shared(object) => {
            if object
                .typed::<crate::ops::polys::element_state::Owner>()
                .is_some()
            {
                let identity = object.identity();
                if let Some((_, source)) = memo.owned_elements.get(&identity) {
                    return Ok(source.clone());
                }
                let (domain, coefficient) =
                    crate::elements::element_of(c, &Value::Shared(object.clone()))?.ok_or_else(
                        || bela_core::Error::Type("expected a coefficient transport".into()),
                    )?;
                let source = project(c, Value::element(&domain, coefficient), memo)?;
                memo.owned_elements
                    .insert(identity, (object, source.clone()));
                return Ok(source);
            }
            if let Some((ring, field)) = crate::ops::polys::parents::core(&object)? {
                memo.parent(c, &ring, u8::from(field))
            } else {
                Ok(Value::Shared(object))
            }
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let (ring, field) = crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            memo.parent(c, &ring, u8::from(*field))
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let ring = crate::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            memo.parent(c, &ring, 2)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let value = crate::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                let identity = Arc::as_ptr(&value) as usize;
                if let Some((_, source)) = memo.puiseux.get(&identity) {
                    return Ok(source.clone());
                }
                let captured = match &value.source {
                    Some(parent) if source_instance(c, parent)? => Some(parent.clone()),
                    _ => None,
                };
                let parent = match captured {
                    Some(parent) => parent,
                    None => memo.parent(c, &value.p.ring, 2)?,
                };
                let transport = Arc::new(crate::ops::polys::ring_series::PuiseuxValue {
                    p: value.p.clone(),
                    source: Some(parent),
                });
                let source = crate::ops::polys::puiseux_general14::with_parent(c, transport)?;
                memo.puiseux
                    .insert(identity, (value.clone(), source.clone()));
                Ok(source)
            }
        }
        Value::Tuple(values) => Ok(Value::Tuple(
            values
                .into_iter()
                .map(|value| project(c, value, memo))
                .collect::<Result<_>>()?,
        )),
        Value::List(values) => Ok(Value::List(
            values
                .into_iter()
                .map(|value| project(c, value, memo))
                .collect::<Result<_>>()?,
        )),
        Value::Dict(values) => Ok(Value::Dict(
            values
                .into_iter()
                .map(|(key, value)| Ok((project(c, key, memo)?, project(c, value, memo)?)))
                .collect::<Result<_>>()?,
        )),
        value => Ok(value),
    }
}
crate::register_ops! {}
