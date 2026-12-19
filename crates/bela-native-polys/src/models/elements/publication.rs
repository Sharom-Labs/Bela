//! Data publication for mathematical snapshots with general source parents.
//! There is no arithmetic here: constructor callbacks receive the already
//! computed coefficients and the exact logical parent captured by the codec.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, instance};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_polys::domain::{Coef, Dom};

pub fn polynomial_entries(coef: &Coef) -> Result<Value> {
    match coef {
        Coef::Poly(poly) => Ok(Value::Dict(
            poly.terms
                .in_order()
                .map(|(monom, coefficient)| {
                    (
                        Value::Tuple(monom.iter().map(|&n| Value::int_u64(n as u64)).collect()),
                        Value::element(&poly.ring.dom, coefficient.clone()),
                    )
                })
                .collect(),
        )),
        Coef::BigPoly(poly) => Ok(Value::Dict(
            poly.terms
                .in_order()
                .map(|(monom, coefficient)| {
                    (
                        Value::Tuple(monom.iter().map(|n| Value::Int(n.clone().into())).collect()),
                        Value::element(&poly.ring.dom, coefficient.clone()),
                    )
                })
                .collect(),
        )),
        _ => Err(bela_core::Error::Type("expected a polynomial coefficient".into()).into()),
    }
}

fn polynomial(c: &Ctx<'_>, parent: &Value, coef: &Coef) -> Result<Value> {
    attr::call(c, parent, "dtype", vec![polynomial_entries(coef)?])
}

/// Publish one leaf. Intrinsic parents keep their existing representation;
/// only an actual general source instance authorizes source reconstruction.
pub fn leaf(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if let Some(value) = crate::models::transport::puiseux(&(value)) {
        return crate::ops::polys::puiseux_general14::with_parent(c, value.clone());
    }
    let __n16_source_46 = &value;
    let Some(element) = crate::models::transport::elem(&__n16_source_46) else {
        return Ok(value);
    };
    let Some(parent) = &element.parent else {
        return Ok(value);
    };
    let parent = Value::Shared(parent.clone());
    if instance::of(&parent).is_none() {
        return Ok(value);
    }
    match (&element.dom, &element.coef) {
        (Dom::Poly(_), coef @ (Coef::Poly(_) | Coef::BigPoly(_))) => polynomial(c, &parent, coef),
        (Dom::Frac(_), coef @ (Coef::Frac(_) | Coef::BigFrac(_))) => {
            let (numer, denom) = match coef {
                Coef::Frac(frac) => (
                    Coef::Poly(Arc::new(frac.numer.clone())),
                    Coef::Poly(Arc::new(frac.denom.clone())),
                ),
                Coef::BigFrac(frac) => (
                    Coef::BigPoly(Arc::new(frac.numer.clone())),
                    Coef::BigPoly(Arc::new(frac.denom.clone())),
                ),
                _ => unreachable!("fraction coefficient"),
            };
            let ring = attr::get(c, &parent, "ring")?;
            let numer = polynomial(c, &ring, &numer)?;
            let denom = polynomial(c, &ring, &denom)?;
            attr::call(c, &parent, "dtype", vec![numer, denom])
        }
        _ => Ok(value),
    }
}

/// Materialize transient result containers for value-only adapters. General
/// object graphs are already source-owned and must never be snapshotted here.
pub fn result(c: &Ctx<'_>, value: Value) -> Result<Value> {
    // Pure intrinsic workloads keep the original result tree verbatim.
    if !crate::ops::polys::parents::has_source_projections() {
        return Ok(value);
    }
    result_with_memo(c, value, &mut PublicationMemo::default())
}

#[derive(Default)]
struct PublicationMemo {
    elements: std::collections::HashMap<usize, (Arc<crate::Element>, Value)>,
    puiseux: std::collections::HashMap<
        usize,
        (Arc<crate::ops::polys::ring_series::PuiseuxValue>, Value),
    >,
}

fn result_with_memo(c: &Ctx<'_>, value: Value, memo: &mut PublicationMemo) -> Result<Value> {
    if let Some(element) = crate::models::transport::elem(&(&value))
        && element
            .parent
            .as_ref()
            .is_some_and(|parent| instance::of(&Value::Shared(parent.clone())).is_some())
    {
        let identity = Arc::as_ptr(&element) as usize;
        if let Some((_, projected)) = memo.elements.get(&identity) {
            return Ok(projected.clone());
        }
        // Keep the input allocation alive for this transaction, so a
        // constructor callback cannot cause a stale pointer-key collision.
        let owner = element.clone();
        let projected = leaf(c, value)?;
        memo.elements.insert(identity, (owner, projected.clone()));
        return Ok(projected);
    }
    if let Some(element) = crate::models::transport::puiseux(&(&value)) {
        let identity = Arc::as_ptr(&element) as usize;
        if let Some((_, projected)) = memo.puiseux.get(&identity) {
            return Ok(projected.clone());
        }
        let owner = element.clone();
        let projected = leaf(c, value)?;
        memo.puiseux.insert(identity, (owner, projected.clone()));
        return Ok(projected);
    }
    match value {
        Value::Tuple(values) => Ok(Value::Tuple(
            values
                .into_iter()
                .map(|v| result_with_memo(c, v, memo))
                .collect::<Result<_>>()?,
        )),
        Value::List(values) => Ok(Value::List(
            values
                .into_iter()
                .map(|v| result_with_memo(c, v, memo))
                .collect::<Result<_>>()?,
        )),
        Value::Dict(values) => Ok(Value::Dict(
            values
                .into_iter()
                .map(|(k, v)| Ok((result_with_memo(c, k, memo)?, result_with_memo(c, v, memo)?)))
                .collect::<Result<_>>()?,
        )),
        value => leaf(c, value),
    }
}

pub fn source_polynomial(c: &Ctx<'_>, parent: &Value, coef: &Coef) -> Result<Value> {
    let spec = &crate::ops::polys::sparse_element_general14::CLASS;
    let class = base::global_value(
        c,
        "sympy.polys.rings",
        "PolyElement",
        Value::ClassIdentity(spec.identity()),
    )?;
    base::construct(
        c,
        &class,
        vec![parent.clone(), polynomial_entries(coef)?],
        vec![],
    )
}
