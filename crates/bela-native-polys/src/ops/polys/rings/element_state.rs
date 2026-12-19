//! Mutable coefficient storage with cycle-free ownership of a parent graph.
//!
//! A parent holds `Storage`, not `Owner`. An exposed owner holds both the
//! storage and its parent; storage caches that owner weakly. Consequently a
//! live element retains its parent, without parent -> element -> parent cycles.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{
    Result, Value,
    shared::{Shared, SharedObject, WeakObject},
};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::domain::{Coef, Dom};

#[derive(Clone)]
pub enum Payload {
    Scalar(Arc<Coef>),
    Fraction {
        numer: Shared<Storage>,
        denom: Shared<Storage>,
    },
}
pub struct Storage {
    pub dom: Dom,
    pub payload: Payload,
    pub owner: Option<WeakObject>,
}
impl Storage {
    pub fn scalar(&self) -> &Arc<Coef> {
        let Payload::Scalar(value) = &self.payload else {
            unreachable!("polynomial scalar storage")
        };
        value
    }
    pub fn scalar_mut(&mut self) -> &mut Arc<Coef> {
        let Payload::Scalar(value) = &mut self.payload else {
            unreachable!("polynomial scalar storage")
        };
        value
    }
}
pub struct Owner {
    pub storage: Shared<Storage>,
    pub parent: SharedObject,
}
pub fn storage(dom: Dom, coefficient: Coef) -> Shared<Storage> {
    if let Dom::Frac(r) = &dom {
        let pair = match coefficient {
            Coef::Frac(ref f) => Some((
                Coef::Poly(Arc::new(f.numer.clone())),
                Coef::Poly(Arc::new(f.denom.clone())),
            )),
            Coef::BigFrac(ref f) => Some((
                bela_polys::domain::wide::pack_polynomial(f.numer.clone()),
                bela_polys::domain::wide::pack_polynomial(f.denom.clone()),
            )),
            _ => None,
        };
        if let Some((n, d)) = pair {
            let k = Dom::Poly(r.clone());
            return fraction(dom.clone(), storage(k.clone(), n), storage(k, d));
        }
    }
    Shared::new(
        "ElementStorage",
        Storage {
            dom,
            payload: Payload::Scalar(Arc::new(coefficient)),
            owner: None,
        },
    )
}
pub fn fraction(dom: Dom, numer: Shared<Storage>, denom: Shared<Storage>) -> Shared<Storage> {
    Shared::new(
        "ElementStorage",
        Storage {
            dom,
            payload: Payload::Fraction { numer, denom },
            owner: None,
        },
    )
}
pub fn fraction_parts(
    storage: &Shared<Storage>,
) -> Result<Option<(Shared<Storage>, Shared<Storage>)>> {
    let data = storage.lock().map_err(|_| poisoned())?;
    Ok(match &data.payload {
        Payload::Fraction { numer, denom } => Some((numer.clone(), denom.clone())),
        _ => None,
    })
}
/// Clone links under a lock, then recurse without holding any parent lock.
pub fn snapshot_storage(storage: &Shared<Storage>) -> Result<(Dom, Arc<Coef>)> {
    let (dom, payload) = {
        let data = storage.lock().map_err(|_| poisoned())?;
        (data.dom.clone(), data.payload.clone())
    };
    let coefficient = match payload {
        Payload::Scalar(value) => value,
        Payload::Fraction { numer, denom } => {
            Arc::new(bela_polys::domain::wide::raw_fraction_from_polynomials(
                snapshot_storage(&numer)?.1.as_ref().clone(),
                snapshot_storage(&denom)?.1.as_ref().clone(),
            ))
        }
    };
    Ok((dom, coefficient))
}
pub fn poisoned() -> crate::NativeError {
    Error::Type("shared coefficient storage poisoned".into()).into()
}
/// Reuse a live exposed owner; no runtime callback or destruction under lock.
pub fn own(storage: &Shared<Storage>, parent: &SharedObject) -> Result<Shared<Owner>> {
    let previous = storage.lock().map_err(|_| poisoned())?.owner.clone();
    if let Some(owner) = previous.and_then(|w| w.upgrade()).and_then(|o| o.typed()) {
        return Ok(owner);
    }
    let kind = match storage.lock().map_err(|_| poisoned())?.dom {
        Dom::Poly(_) => "PolyElement",
        Dom::Frac(_) => "FracElement",
        Dom::FinExt(_) => "ExtensionElement",
        _ => "DomainElement",
    };
    let owner = Shared::with_protocols(
        kind,
        &crate::runtime::shared_protocols::ELEMENT,
        Owner {
            storage: storage.clone(),
            parent: parent.clone(),
        },
    );
    let existing = {
        let mut data = storage.lock().map_err(|_| poisoned())?;
        let existing = data
            .owner
            .as_ref()
            .and_then(WeakObject::upgrade)
            .and_then(|o| o.typed());
        if existing.is_none() {
            data.owner = Some(owner.object().downgrade());
        }
        existing
    };
    Ok(existing.unwrap_or(owner))
}
pub fn snapshot(owner: &Shared<Owner>) -> Result<(Dom, Arc<Coef>)> {
    let storage = owner.lock().map_err(|_| poisoned())?.storage.clone();
    snapshot_storage(&storage)
}
pub fn value(storage: &Shared<Storage>, parent: &SharedObject) -> Result<Value> {
    Ok(Value::Shared(own(storage, parent)?.object()))
}
pub fn read(value: &Value) -> Result<Option<(Dom, Coef)>> {
    let Value::Shared(object) = value else {
        return Ok(None);
    };
    let Some(owner) = object.typed::<Owner>() else {
        return Ok(None);
    };
    let (dom, coefficient) = snapshot(&owner)?;
    Ok(Some((dom, coefficient.as_ref().clone())))
}
/// The closure is engine-only: extract/call all runtime arguments beforehand.
pub fn update<R>(storage: &Shared<Storage>, f: impl FnOnce(&mut Coef) -> R) -> Result<R> {
    let mut data = storage.lock().map_err(|_| poisoned())?;
    match &mut data.payload {
        Payload::Scalar(value) => Ok(f(Arc::make_mut(value))),
        Payload::Fraction { .. } => Err(Error::Type("expected a polynomial element".into()).into()),
    }
}
/// Independent mutable storage, sharing only immutable coefficient subtrees.
pub fn fork(storage: &Shared<Storage>) -> Result<Shared<Storage>> {
    let (dom, payload) = {
        let data = storage.lock().map_err(|_| poisoned())?;
        (data.dom.clone(), data.payload.clone())
    };
    match payload {
        Payload::Scalar(value) => Ok(Shared::new(
            "ElementStorage",
            Storage {
                dom,
                payload: Payload::Scalar(value),
                owner: None,
            },
        )),
        Payload::Fraction { numer, denom } => Ok(fraction(dom, fork(&numer)?, fork(&denom)?)),
    }
}

/// Sparse map mutation, after runtime key/coefficient extraction.
pub fn poly_set(
    storage: &Shared<Storage>,
    monomial: Vec<num_bigint::BigInt>,
    coefficient: Coef,
) -> Result<()> {
    use num_traits::ToPrimitive;
    update(storage, |value| {
        let small = monomial
            .iter()
            .map(ToPrimitive::to_usize)
            .collect::<Option<Vec<_>>>();
        if let Coef::Poly(p) = value
            && let Some(key) = small
            && key.iter().all(|e| {
                u64::try_from(*e).is_ok_and(|n| n <= bela_polys::rings::big::MAX_EXPONENT)
            })
        {
            let p = Arc::make_mut(p);
            if coefficient.is_zero() {
                p.terms.remove(&key);
            } else {
                p.terms.insert(key, coefficient);
            }
            return;
        }
        let mut p = match value {
            Coef::Poly(p) => bela_polys::rings::big::BigPoly::from_small(p),
            Coef::BigPoly(p) => (**p).clone(),
            _ => unreachable!("polynomial storage"),
        };
        if coefficient.is_zero() {
            p.terms.remove(&monomial);
        } else {
            p.terms.insert(monomial, coefficient);
        }
        *value = bela_polys::domain::wide::pack_polynomial(p);
    })
}
pub fn poly_remove(storage: &Shared<Storage>, monomial: Vec<num_bigint::BigInt>) -> Result<bool> {
    use num_traits::ToPrimitive;
    update(storage, |value| match value {
        Coef::Poly(p) => monomial
            .iter()
            .map(ToPrimitive::to_usize)
            .collect::<Option<Vec<_>>>()
            .is_some_and(|key| Arc::make_mut(p).terms.remove(&key).is_some()),
        Coef::BigPoly(p) => Arc::make_mut(p).terms.remove(&monomial).is_some(),
        _ => unreachable!("polynomial storage"),
    })
}

pub fn receiver(c: &crate::Ctx<'_>, v: &Value) -> Result<Shared<Owner>> {
    c.host
        .shared_object(v)?
        .and_then(|o| o.typed::<Owner>())
        .ok_or_else(|| Error::Type("expected a mutable coefficient element".into()).into())
}
pub(super) fn source_element(c: &crate::Ctx<'_>, v: &Value, field: bool) -> Result<Option<Value>> {
    let shared = match v {
        Value::Shared(shared) => Some(shared.clone()),
        _ => c.host.shared_object(v)?,
    };
    let Some(shared) = shared else {
        return Ok(None);
    };
    let value = Value::Shared(shared);
    let Some(state) = crate::object::instance::of(&value) else {
        return Ok(None);
    };
    let expected = if field {
        "sympy.polys.fields.FracElement"
    } else {
        "sympy.polys.rings.PolyElement"
    };
    Ok((crate::object::instance::spec(&state)?.key == expected).then_some(value))
}
fn source_key(c: &crate::Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(Value::Tuple(
        key(c, value)?
            .into_iter()
            .map(|n| Value::Int(bela_core::Integer::from_big(n)))
            .collect(),
    ))
}
pub fn key(c: &crate::Ctx<'_>, v: &Value) -> Result<Vec<num_bigint::BigInt>> {
    super::distributed::seq(c, v)?
        .iter()
        .map(|v| c.host.index_integer(v).map(|n| n.to_big()))
        .collect()
}
pub fn element_storage(c: &crate::Ctx<'_>, v: &Value) -> Result<Shared<Storage>> {
    Ok(receiver(c, v)?
        .lock()
        .map_err(|_| poisoned())?
        .storage
        .clone())
}
use crate::op::{Op, Ty, pos};
pub static SET: Op = Op::function(
    "_poly_element_set",
    "sympy_bela._runtime.poly_element_set",
    &[
        pos("element", Ty::Any),
        pos("monomial", Ty::Any),
        pos("coefficient", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        if let Some(element) = source_element(c, &a.value(0), false)? {
            use crate::object::{attr, slot};
            let ring = attr::get(c, &element, "ring")?;
            let monomial = key(c, &a.value(1))?;
            let count = c.host.index_integer(&attr::get(c, &ring, "ngens")?)?;
            if num_bigint::BigInt::from(monomial.len()) != count.to_big() {
                return Err(
                    Error::InvalidArgument(format!("invalid monomial {monomial:?}")).into(),
                );
            }
            let key = Value::Tuple(
                monomial
                    .into_iter()
                    .map(|n| Value::Int(bela_core::Integer::from_big(n)))
                    .collect(),
            );
            let domain = c
                .domain(&attr::get(c, &ring, "domain")?)?
                .ok_or_else(|| Error::Type("expected a polynomial coefficient domain".into()))?;
            let coefficient = crate::elements::convert(c, &a.value(2), &domain)?;
            if coefficient.is_zero() {
                if slot::contains(c, &element, &key)? {
                    slot::del_item(c, &element, &key)?;
                }
            } else {
                slot::set_item(c, &element, key, Value::element(&domain, coefficient))?;
            }
            return Ok(Value::None);
        }
        let storage = element_storage(c, &a.value(0))?;
        let monomial = key(c, &a.value(1))?;
        let Dom::Poly(ring) = storage.lock().map_err(|_| poisoned())?.dom.clone() else {
            return Err(Error::Type("expected a polynomial element".into()).into());
        };
        if monomial.len() != ring.ngens() {
            return Err(Error::InvalidArgument(format!("invalid monomial {monomial:?}")).into());
        }
        let coefficient = crate::elements::convert(c, &a.value(2), &ring.dom)?;
        poly_set(&storage, monomial, coefficient)?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static GET: Op = Op::function(
    "_poly_element_get",
    "sympy_bela._runtime.poly_element_get",
    &[pos("element", Ty::Any), pos("monomial", Ty::Any)],
    Ty::Any,
    |c, a| {
        use num_traits::ToPrimitive;
        if let Some(element) = source_element(c, &a.value(0), false)? {
            return crate::object::slot::get_item(c, &element, &source_key(c, &a.value(1))?);
        }
        let storage = element_storage(c, &a.value(0))?;
        let monomial = key(c, &a.value(1))?;
        let (dom, coefficient) = snapshot_storage(&storage)?;
        let Dom::Poly(ring) = dom else {
            return Err(Error::Type("expected a polynomial element".into()).into());
        };
        let coefficient = match coefficient.as_ref() {
            Coef::Poly(p) => monomial
                .iter()
                .map(ToPrimitive::to_usize)
                .collect::<Option<Vec<_>>>()
                .and_then(|key| p.terms.get(&key))
                .cloned(),
            Coef::BigPoly(p) => p.terms.get(&monomial).cloned(),
            _ => None,
        };
        coefficient
            .map(|v| Value::element(&ring.dom, v))
            .ok_or_else(|| Error::Key(format!("{monomial:?}")).into())
    },
)
.borrow_objects();
pub static COPY: Op = Op::function(
    "_poly_element_copy",
    "sympy_bela._runtime.poly_element_copy",
    &[pos("element", Ty::Any)],
    Ty::Any,
    |c, a| {
        let source = match source_element(c, &a.value(0), false)? {
            Some(element) => Some(element),
            None => source_element(c, &a.value(0), true)?,
        };
        if let Some(element) = source {
            return crate::object::attr::call(c, &element, "copy", vec![]);
        }
        // Immutable C coefficient values have no view to retain; clone them
        // into a fresh shared graph without treating mutations as in-place.
        if let Some(element) = crate::models::transport::elem(&(a.value(0))) {
            let parent = match &element.dom {
                Dom::Poly(ring) => super::parents::state(ring.clone(), false),
                Dom::Frac(ring) => super::parents::state(ring.clone(), true),
                _ => {
                    return Err(Error::Type("expected a mutable coefficient element".into()).into());
                }
            };
            return value(
                &storage(element.dom.clone(), element.coef.clone()),
                &parent.object(),
            );
        }
        let owner = receiver(c, &a.value(0))?;
        let (storage, parent) = {
            let owner = owner.lock().map_err(|_| poisoned())?;
            (owner.storage.clone(), owner.parent.clone())
        };
        value(&fork(&storage)?, &parent)
    },
)
.borrow_objects();
pub static CLEAR: Op = Op::function(
    "_poly_element_clear",
    "sympy_bela._runtime.poly_element_clear",
    &[pos("element", Ty::Any)],
    Ty::Any,
    |c, a| {
        if let Some(element) = source_element(c, &a.value(0), false)? {
            crate::object::attr::call(c, &element, "clear", vec![])?;
            return Ok(Value::None);
        }
        update(&element_storage(c, &a.value(0))?, |v| match v {
            Coef::Poly(p) => Arc::make_mut(p).terms.clear(),
            Coef::BigPoly(p) => Arc::make_mut(p).terms.clear(),
            _ => (),
        })?;
        Ok(Value::None)
    },
)
.borrow_objects();

pub static FRAC_GET: Op = Op::function(
    "_frac_element_get",
    "sympy_bela._runtime.frac_element_get",
    &[pos("element", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    |c, a| {
        if let Some(element) = source_element(c, &a.value(0), true)? {
            let name = c.host.to_str(&a.value(1))?;
            return match name.as_str() {
                "field" | "numer" | "denom" => crate::object::attr::get(c, &element, &name),
                _ => Err(Error::Attribute(format!(
                    "'FracElement' object has no attribute '{name}'"
                ))
                .into()),
            };
        }
        let owner = receiver(c, &a.value(0))?;
        let (storage, parent) = {
            let o = owner.lock().map_err(|_| poisoned())?;
            (o.storage.clone(), o.parent.clone())
        };
        let (numer, denom) = fraction_parts(&storage)?
            .ok_or_else(|| Error::Type("expected a fraction element".into()))?;
        let name = c.host.to_str(&a.value(1))?;
        if name == "field" {
            return Ok(Value::Shared(parent));
        }
        let parent = parent
            .typed::<super::parents::Parent>()
            .ok_or_else(|| Error::Type("expected a fraction field".into()))?;
        let ring = super::parents::fraction_peers(&parent)?.ring;
        match name.as_str() {
            "numer" => value(&numer, &ring.object()),
            "denom" => value(&denom, &ring.object()),
            _ => Err(
                Error::Attribute(format!("'FracElement' object has no attribute '{name}'")).into(),
            ),
        }
    },
)
.borrow_objects();
