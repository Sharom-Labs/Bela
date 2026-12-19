//! Engine ownership of sparse polynomial-ring and fraction-field parents.
//!
//! Mathematical definitions are immutable; runtime attributes are stored beside
//! them in the same shared allocation. The weak registry is keyed by allocation,
//! not mathematical equality: equal, independently created rings stay distinct.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    Ctx, Result, Value,
    shared::{Shared, SharedObject, WeakObject},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use bela_core::Error;
use bela_polys::rings::PolyRing;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

#[derive(Clone)]
pub struct PolyPeers {
    pub generators: Vec<Shared<super::element_state::Storage>>,
}
#[derive(Clone)]
pub struct FracPeers {
    pub ring: State,
    pub generators: Vec<Shared<super::element_state::Storage>>,
    pub zero: Shared<super::element_state::Storage>,
    pub one: Shared<super::element_state::Storage>,
    pub dtype: Shared<super::element_state::Storage>,
}
pub struct Parent {
    pub source_parent: Option<State>,
    pub fractions: Option<FracPeers>,
    pub polynomials: Option<PolyPeers>,
    pub core: Arc<PolyRing>,
    pub field: bool,
    /// Original runtime objects are ownership/identity metadata, not algorithms.
    pub domain_origin: Option<Value>,
    pub symbols_origin: Option<Value>,
    pub attributes: Vec<(String, Value)>,
}
pub type State = Shared<Parent>;
pub type Key = (usize, bool);
pub static PARENTS: Mutex<Option<HashMap<Key, WeakObject>>> = Mutex::new(None);

// Transient source projections carry logical ownership, not a second parent
// definition. Weak edges on both sides neither pin a snapshot nor its source.
// Checking the mathematical allocation also rejects stale/reused pointer keys.
type SourceProjection = (std::sync::Weak<PolyRing>, WeakObject);
static SOURCE_PROJECTIONS: Mutex<Option<HashMap<Key, SourceProjection>>> = Mutex::new(None);
static HAS_SOURCE_PROJECTIONS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn remember_source(core: &Arc<PolyRing>, field: bool, source: &SharedObject) {
    let mut registry = SOURCE_PROJECTIONS.lock().unwrap();
    let registry = registry.get_or_insert_with(HashMap::new);
    if registry.len() >= 128 && registry.len() % 64 == 0 {
        registry.retain(|_, (snapshot, source)| snapshot.strong_count() != 0 && source.is_alive());
    }
    registry.insert(key(core, field), (Arc::downgrade(core), source.downgrade()));
    HAS_SOURCE_PROJECTIONS.store(true, std::sync::atomic::Ordering::Release);
}

pub fn has_source_projections() -> bool {
    HAS_SOURCE_PROJECTIONS.load(std::sync::atomic::Ordering::Acquire)
}

pub fn source_of(core: &Arc<PolyRing>, field: bool) -> Option<SharedObject> {
    // Legacy intrinsic-only workloads need no additional registry lock.
    if !has_source_projections() {
        return None;
    }
    let entry = SOURCE_PROJECTIONS
        .lock()
        .unwrap()
        .as_ref()?
        .get(&key(core, field))?
        .clone();
    let snapshot = entry.0.upgrade()?;
    if !Arc::ptr_eq(&snapshot, core) {
        return None;
    }
    entry.1.upgrade()
}
pub fn key(core: &Arc<PolyRing>, field: bool) -> Key {
    (Arc::as_ptr(core) as usize, field)
}
pub fn lookup(core: &Arc<PolyRing>, field: bool) -> Option<State> {
    PARENTS
        .lock()
        .unwrap()
        .as_ref()?
        .get(&key(core, field))?
        .upgrade()?
        .typed()
}
pub fn state(core: Arc<PolyRing>, field: bool) -> State {
    if let Some(state) = lookup(&core, field) {
        return state;
    }
    fresh_state(core, field)
}
// Fresh definitions need no preliminary registry probe. The locked insertion
// still checks for an existing owner, making concurrent publication safe.
pub fn fresh_state(core: Arc<PolyRing>, field: bool) -> State {
    let state = Shared::with_protocols(
        if field { "FracField" } else { "PolyRing" },
        &crate::runtime::shared_protocols::PARENT,
        Parent {
            source_parent: None,
            fractions: None,
            polynomials: None,
            core: core.clone(),
            field,
            domain_origin: None,
            symbols_origin: None,
            attributes: vec![],
        },
    );
    let mut registry = PARENTS.lock().unwrap();
    let registry = registry.get_or_insert_with(HashMap::new);
    // No runtime object is released while the registry is locked.
    if let Some(existing) = registry
        .get(&key(&core, field))
        .and_then(WeakObject::upgrade)
        .and_then(|s| s.typed())
    {
        return existing;
    }
    if registry.len() >= 128 && registry.len() % 64 == 0 {
        registry.retain(|_, v| v.is_alive());
    }
    registry.insert(key(&core, field), state.object().downgrade());
    state
}
pub fn value(core: Arc<PolyRing>, field: bool) -> Value {
    Value::Shared(state(core, field).object())
}
pub fn value_with_domain(
    ctx: &Ctx<'_>,
    core: Arc<PolyRing>,
    field: bool,
    domain: Value,
) -> Result<Value> {
    let state = fresh_state(core, field);
    if matches!(domain, Value::Foreign(_)) && ctx.host.domain_object(&domain)?.is_some() {
        let previous = {
            state
                .lock()
                .map_err(|_| Error::Type("shared polynomial parent state poisoned".into()))?
                .domain_origin
                .replace(domain)
        };
        drop(previous);
    }
    Ok(Value::Shared(state.object()))
}
pub fn core(object: &SharedObject) -> Result<Option<(Arc<PolyRing>, bool)>> {
    let Some(state) = object.typed::<Parent>() else {
        return Ok(None);
    };
    let parent = state
        .lock()
        .map_err(|_| Error::Type("shared polynomial parent state poisoned".into()))?;
    Ok(Some((parent.core.clone(), parent.field)))
}
pub fn polynomial_peers(state: &State) -> Result<PolyPeers> {
    let core = {
        let parent = state
            .lock()
            .map_err(|_| Error::Type("shared polynomial parent state poisoned".into()))?;
        if let Some(peers) = &parent.polynomials {
            return Ok(peers.clone());
        }
        if parent.field {
            return Err(Error::Type("expected a polynomial ring".into()).into());
        }
        parent.core.clone()
    };
    let dom = bela_polys::domain::Dom::Poly(core.clone());
    let make = |p| {
        super::element_state::storage(dom.clone(), bela_polys::domain::Coef::Poly(Arc::new(p)))
    };
    let peers = PolyPeers {
        generators: (0..core.ngens())
            .map(|i| make(bela_polys::rings::SPoly::generator(&core, i)))
            .collect(),
    };
    let result = {
        let mut parent = state
            .lock()
            .map_err(|_| Error::Type("shared polynomial parent state poisoned".into()))?;
        parent
            .polynomials
            .get_or_insert_with(|| peers.clone())
            .clone()
    };
    Ok(result)
}
pub fn fraction_peers(parent: &State) -> Result<FracPeers> {
    use super::element_state as e;
    use bela_polys::{
        domain::{Coef, Dom},
        rings::SPoly,
    };
    let core = {
        let p = parent
            .lock()
            .map_err(|_| Error::Runtime("parent state poisoned".into()))?;
        if let Some(peers) = &p.fractions {
            return Ok(peers.clone());
        }
        if !p.field {
            return Err(Error::Type("expected a fraction field".into()).into());
        }
        p.core.clone()
    };
    let ring = state(core.clone(), false);
    let polynomial = |p| e::storage(Dom::Poly(core.clone()), Coef::Poly(Arc::new(p)));
    let make = |numer| {
        e::fraction(
            Dom::Frac(core.clone()),
            numer,
            polynomial(SPoly::one(&core)),
        )
    };
    let peers = FracPeers {
        generators: polynomial_peers(&ring)?
            .generators
            .into_iter()
            .map(make)
            .collect(),
        zero: make(polynomial(SPoly::zero(&core))),
        one: make(polynomial(SPoly::one(&core))),
        dtype: make(polynomial(SPoly::zero(&core))),
        ring,
    };
    let result = parent
        .lock()
        .map_err(|_| Error::Runtime("parent state poisoned".into()))?
        .fractions
        .get_or_insert_with(|| peers.clone())
        .clone();
    Ok(result)
}
pub fn attribute(ctx: &Ctx<'_>, state: &State, name: &str) -> Result<Value> {
    let field = state
        .lock()
        .map_err(|_| Error::Runtime("parent state poisoned".into()))?
        .field;
    if field && ["ring", "gens", "zero", "one", "_dtype_receiver"].contains(&name) {
        let peers = fraction_peers(state)?;
        let origin = state
            .lock()
            .map_err(|_| Error::Runtime("parent state poisoned".into()))?
            .source_parent
            .clone()
            .unwrap_or_else(|| state.clone())
            .object();
        return match name {
            "ring" => Ok(Value::Shared(peers.ring.object())),
            "gens" => Ok(Value::Tuple(
                peers
                    .generators
                    .iter()
                    .map(|storage| super::element_state::value(storage, &origin))
                    .collect::<Result<Vec<_>>>()?,
            )),
            _ => super::element_state::value(
                match name {
                    "zero" => &peers.zero,
                    "one" => &peers.one,
                    _ => &peers.dtype,
                },
                &origin,
            ),
        };
    }
    if ["gens", "zero", "one"].contains(&name) {
        let peers = polynomial_peers(state)?;
        if name == "gens" {
            return Ok(Value::Tuple(
                peers
                    .generators
                    .iter()
                    .map(|p| super::element_state::value(p, &state.object()))
                    .collect::<Result<Vec<_>>>()?,
            ));
        }
        // PolyRing constants are factories, unlike FracField's stored values.
        let core = state
            .lock()
            .map_err(|_| Error::Type("shared polynomial parent state poisoned".into()))?
            .core
            .clone();
        let coefficient = if name == "zero" {
            bela_polys::rings::SPoly::zero(&core)
        } else {
            bela_polys::rings::SPoly::one(&core)
        };
        let storage = super::element_state::storage(
            bela_polys::domain::Dom::Poly(core),
            bela_polys::domain::Coef::Poly(Arc::new(coefficient)),
        );
        return super::element_state::value(&storage, &state.object());
    }
    let parent = state
        .lock()
        .map_err(|_| Error::Type("shared polynomial parent state poisoned".into()))?;
    match name {
        "domain" => Ok(Value::Domain(parent.core.dom.clone())),
        "symbols" => Ok(Value::Tuple(
            parent
                .core
                .symbols
                .iter()
                .map(|g| Value::Expr(ctx.core.gen_expr(g)))
                .collect(),
        )),
        "ngens" => Ok(Value::int(parent.core.ngens() as i64)),
        _ => parent
            .attributes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .ok_or_else(|| {
                Error::Attribute(format!(
                    "{} has no attribute '{name}'",
                    if parent.field {
                        "FracField"
                    } else {
                        "PolyRing"
                    }
                ))
                .into()
            }),
    }
}
pub fn fork(state: &State) -> Result<State> {
    let (core, field, domain, symbols, attributes, fractions) = {
        let p = state
            .lock()
            .map_err(|_| Error::Type("shared polynomial parent state poisoned".into()))?;
        (
            p.core.clone(),
            p.field,
            p.domain_origin.clone(),
            p.symbols_origin.clone(),
            p.attributes.clone(),
            p.fractions.clone(),
        )
    };
    let copy = PolyRing::with_order(core.symbols.clone(), core.dom.clone(), core.order);
    let copy = self::state(copy, field);
    {
        let mut p = copy
            .lock()
            .map_err(|_| Error::Type("shared polynomial parent state poisoned".into()))?;
        p.domain_origin = domain;
        p.symbols_origin = symbols;
        p.attributes = attributes;
        if field {
            p.fractions = fractions;
            p.source_parent = Some(state.clone());
        }
    }
    Ok(copy)
}
pub fn set_attribute(state: &State, name: String, value: Value) -> Result<()> {
    if [
        "domain",
        "symbols",
        "ngens",
        "order",
        "gens",
        "zero",
        "one",
        "dtype",
        "ring",
        "__class__",
        "__dict__",
        "__weakref__",
    ]
    .contains(&name.as_str())
    {
        return Err(
            Error::Attribute(format!("parent definition field '{name}' is read-only")).into(),
        );
    }
    let previous = {
        let mut parent = state
            .lock()
            .map_err(|_| Error::Type("shared polynomial parent state poisoned".into()))?;
        if let Some((_, v)) = parent.attributes.iter_mut().find(|(n, _)| n == &name) {
            Some(std::mem::replace(v, value))
        } else {
            parent.attributes.push((name, value));
            None
        }
    };
    drop(previous);
    Ok(())
}
