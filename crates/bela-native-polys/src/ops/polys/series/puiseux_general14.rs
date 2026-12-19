//! Mathematical codecs for actual source-owned Puiseux records.
//! Class identity authorizes projection; ordinary attribute lookalikes do not.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, iter};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_traits::ToPrimitive;
use std::sync::Arc;

pub fn snapshot(
    c: &Ctx<'_>,
    value: &Value,
) -> Result<Option<crate::ops::polys::ring_series::PuiseuxValue>> {
    if !is_source(c, value, "sympy.polys.puiseux.PuiseuxPoly")? {
        return Ok(None);
    }
    let poly =
        super::sparse_element_general14::machine_polynomial(c, &attr::get(c, value, "poly")?)?;
    let monom = attr::get(c, value, "monom")?;
    let ns = attr::get(c, value, "ns")?;
    let integers = |values: &Value| -> Result<Option<Vec<num_bigint::BigInt>>> {
        if c.host.same_object(values, &Value::None) {
            return Ok(None);
        }
        Ok(Some(
            iter::items(c, values)?
                .iter()
                .map(|v| c.host.index_integer(v).map(|i| i.to_big()))
                .collect::<Result<_>>()?,
        ))
    };
    let monom = integers(&monom)?;
    let ns = integers(&ns)?;
    let mut terms = Vec::new();
    for (exponents, coefficient) in poly.terms.iter() {
        let mut powers = Vec::new();
        for (i, &exponent) in exponents.iter().enumerate() {
            let shift = monom
                .as_ref()
                .map(|v| v.get(i))
                .flatten()
                .cloned()
                .unwrap_or_else(|| 0.into());
            let denominator = ns
                .as_ref()
                .map(|v| v.get(i))
                .flatten()
                .cloned()
                .unwrap_or_else(|| 1.into());
            if denominator == num_bigint::BigInt::from(0) {
                return Err(bela_core::Error::ZeroDivision(
                    "rational with zero denominator".into(),
                )
                .into());
            }
            let rational = num_rational::BigRational::new(
                num_bigint::BigInt::from(exponent) - shift,
                denominator,
            );
            let overflow = || bela_core::Error::Overflow("Puiseux exponent out of range".into());
            let numerator = rational.numer().to_i64().ok_or_else(overflow)?;
            let denominator = rational.denom().to_i64().ok_or_else(overflow)?;
            powers.push(bela_polys::puiseux::Q::new(numerator, denominator));
        }
        terms.push((powers, coefficient.clone()));
    }
    Ok(Some(crate::ops::polys::ring_series::PuiseuxValue {
        p: bela_polys::puiseux::PuiseuxPoly::from_terms(&poly.ring, terms),
        source: Some(attr::get(c, value, "ring")?),
    }))
}

/// Decode either a source record or the existing private mathematical carrier.
pub fn value(c: &Ctx<'_>, value: &Value) -> Result<Option<Arc<super::ring_series::PuiseuxValue>>> {
    if let Some(value) = snapshot(c, value)? {
        return Ok(Some(Arc::new(value)));
    }
    c.host.puiseux_value(value)
}

pub fn ring(c: &Ctx<'_>, value: &Value) -> Result<Option<Arc<bela_polys::rings::PolyRing>>> {
    if is_source(c, value, "sympy.polys.puiseux.PuiseuxRing")? {
        let parent = attr::get(c, value, "poly_ring")?;
        return Ok(c.poly_ring(&parent)?.map(|(ring, _)| ring));
    }
    c.host.puiseux_ring(value)
}

fn is_source(c: &Ctx<'_>, value: &Value, key: &str) -> Result<bool> {
    let Some(spec) = crate::object::class::spec(key) else {
        return Ok(false);
    };
    let shared = match value {
        Value::Shared(object) => Some(object.clone()),
        Value::Foreign(_) => {
            let Some(class) = c.host.native_class_object(spec)? else {
                return Ok(false);
            };
            if !c.host.subclass_of(&c.host.class_of(value)?, &class)? {
                return Ok(false);
            }
            c.host.shared_object(value)?
        }
        _ => None,
    };
    let Some(shared) = shared else {
        return Ok(false);
    };
    let source = Value::Shared(shared);
    let Some(state) = crate::object::instance::of(&source) else {
        return Ok(false);
    };
    if !std::ptr::eq(crate::object::instance::spec(&state)?, spec) {
        return Ok(false);
    }
    Ok(true)
}

fn raw_arguments(
    c: &Ctx<'_>,
    parent: &Value,
    value: &bela_polys::puiseux::PuiseuxPoly,
) -> Result<Vec<Value>> {
    let polynomial_parent = attr::get(c, parent, "poly_ring")?;
    let (poly, monom, ns) = value.sympy_parts();
    let poly = crate::elements::publication::source_polynomial(
        c,
        &polynomial_parent,
        &bela_polys::domain::Coef::Poly(Arc::new(poly)),
    )?;
    let ints = |values: Option<Vec<i64>>| {
        values.map_or(Value::None, |values| {
            Value::Tuple(values.into_iter().map(Value::int).collect())
        })
    };
    Ok(vec![parent.clone(), poly, ints(monom), ints(ns)])
}

pub fn like(
    c: &Ctx<'_>,
    receiver: &Value,
    value: &bela_polys::puiseux::PuiseuxPoly,
) -> Result<Value> {
    let parent = attr::get(c, receiver, "ring")?;
    let args = raw_arguments(c, &parent, value)?;
    let cls = attr::get(c, receiver, "__class__")?;
    attr::call(c, &cls, "_new_raw", args)
}

pub fn with_parent(c: &Ctx<'_>, value: Arc<super::ring_series::PuiseuxValue>) -> Result<Value> {
    if let Some(parent) = &value.source {
        if is_source(c, parent, "sympy.polys.puiseux.PuiseuxRing")? {
            let args = raw_arguments(c, parent, &value.p)?;
            let spec = crate::object::class::spec("sympy.polys.puiseux.PuiseuxPoly")
                .expect("a source Puiseux parent has its coupled polynomial class");
            let cls = crate::object::base::global_value(
                c,
                "sympy.polys.puiseux",
                "PuiseuxPoly",
                Value::ClassIdentity(spec.identity()),
            )?;
            return attr::call(c, &cls, "_new_raw", args);
        }
    }
    Ok(Value::Puiseux(value))
}

pub fn derivative(
    c: &Ctx<'_>,
    receiver: &Value,
    value: Arc<super::ring_series::PuiseuxValue>,
) -> Result<Value> {
    if is_source(c, receiver, "sympy.polys.puiseux.PuiseuxPoly")? {
        like(c, receiver, &value.p)
    } else {
        Ok(Value::Puiseux(value))
    }
}
