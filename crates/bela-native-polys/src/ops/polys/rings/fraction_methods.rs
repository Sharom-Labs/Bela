//! Fraction methods over shared numerator/denominator links.
use super::{element_state as e, parents};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    Ctx, Op, Result, Value,
    op::{Ty, pos},
    shared::Shared,
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::{
    domain::{Coef, Dom},
    rings::PolyRing,
};
fn ring_error(error: bela_polys::domain::PolyError) -> crate::NativeError {
    match error {
        bela_polys::domain::PolyError::Other(message)
            if message == "unable to drop generators" =>
        {
            Error::Polynomial(format!("GeneratorsError: {message}")).into()
        }
        other => super::domains::perr(other),
    }
}
fn receiver(c: &Ctx<'_>, value: &Value) -> Result<(Arc<PolyRing>, Shared<e::Owner>)> {
    if let Some(owner) = c
        .host
        .shared_object(value)?
        .and_then(|o| o.typed::<e::Owner>())
    {
        let storage = owner
            .lock()
            .map_err(|_| Error::Runtime("coefficient state poisoned".into()))?
            .storage
            .clone();
        let dom = storage
            .lock()
            .map_err(|_| Error::Runtime("coefficient state poisoned".into()))?
            .dom
            .clone();
        if let Dom::Frac(ring) = dom {
            return Ok((ring, owner));
        }
    }
    if let Some((Dom::Frac(ring), coefficient)) = crate::elements::element_of(c, value)? {
        let parent = parents::state(ring.clone(), true);
        let storage = e::storage(Dom::Frac(ring.clone()), coefficient);
        return Ok((ring, e::own(&storage, &parent.object())?));
    }
    Err(Error::Type("expected a FracElement".into()).into())
}
macro_rules! method {($id:ident,$name:literal,[$($param:expr),*],$body:expr)=>{
    pub static $id:Op=Op::method(concat!("FracElement.",$name),concat!("sympy.polys.fields.FracElement.",$name),"FracElement",&[pos("self",Ty::Any),$($param),*],Ty::Any,$body).borrow_objects();
};}
method!(PARENT, "parent", [], |c, a| {
    if e::source_element(c, &a.value(0), true)?.is_some() {
        return super::fraction_element_general14::fracelement_parent(c, a);
    }
    let (ring, _) = receiver(c, &a.value(0))?;
    Ok(Value::Domain(Dom::Frac(ring)))
});
method!(TO_POLY, "to_poly", [], |c, a| {
    if e::source_element(c, &a.value(0), true)?.is_some() {
        return super::fraction_element_general14::fracelement_to_poly(c, a);
    }
    let (ring, owner) = receiver(c, &a.value(0))?;
    let (storage, parent) = {
        let o = owner
            .lock()
            .map_err(|_| Error::Runtime("coefficient state poisoned".into()))?;
        (o.storage.clone(), o.parent.clone())
    };
    let (numer, denom) = e::fraction_parts(&storage)?.expect("fraction storage");
    let (k, denominator) = e::snapshot_storage(&denom)?;
    if !k.is_one(&denominator) {
        return Err(Error::InvalidArgument("f.denom should be 1".into()).into());
    }
    let parent = if let Some(parent) = parent.typed::<parents::Parent>() {
        parents::fraction_peers(&parent)?.ring
    } else {
        parents::state(ring, false)
    };
    e::value(&numer, &parent.object())
});
method!(
    SET_FIELD,
    "set_field",
    [pos("new_field", Ty::Any)],
    |c, a| {
        let (ring, owner) = receiver(c, &a.value(0))?;
        let (target, field) = c
            .poly_ring(&a.value(1))?
            .ok_or_else(|| Error::Type("expected a FracField".into()))?;
        if !field {
            return Err(Error::Type("expected a FracField".into()).into());
        }
        if ring == target {
            return Ok(a.value(0));
        }
        let (_, coefficient) = e::snapshot(&owner)?;
        let coefficient = match coefficient.as_ref() {
            Coef::Frac(fraction) => {
                let numer = fraction.numer.set_ring(&target).map_err(ring_error)?;
                let denom = fraction.denom.set_ring(&target).map_err(ring_error)?;
                Coef::Frac(Arc::new(
                    bela_polys::fields::SFrac::new(numer, denom).map_err(super::domains::perr)?,
                ))
            }
            Coef::BigFrac(fraction) => {
                let numer = bela_polys::domain::wide::pack_polynomial(
                    fraction.numer.set_ring(&target).map_err(ring_error)?,
                );
                let denom = bela_polys::domain::wide::pack_polynomial(
                    fraction.denom.set_ring(&target).map_err(ring_error)?,
                );
                bela_polys::domain::wide::fraction_from_polynomials(numer, denom)
                    .map_err(super::domains::perr)?
            }
            _ => return Err(Error::Type("expected a fraction coefficient".into()).into()),
        };
        let storage = e::storage(Dom::Frac(target.clone()), coefficient);
        let parent = parents::state(target, true);
        e::value(&storage, &parent.object())
    }
);

macro_rules! unary {
    ($id:ident,$name:literal,$body:expr) => {
        pub static $id: Op = Op::method(
            concat!("FracElement.", $name),
            concat!("sympy.polys.fields.FracElement.", $name),
            "FracElement",
            &[pos("f", Ty::Any)],
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
unary!(POS, "__pos__", |c, a| {
    if e::source_element(c, &a.value(0), true)?.is_some() {
        return super::fraction_element_general14::fracelement_dunder_pos(c, a);
    }
    let (ring, owner) = receiver(c, &a.value(0))?;
    let (storage, parent) = {
        let o = owner
            .lock()
            .map_err(|_| Error::Runtime("coefficient state poisoned".into()))?;
        (o.storage.clone(), o.parent.clone())
    };
    let (numer, denom) = e::fraction_parts(&storage)?.expect("fraction storage");
    e::value(&e::fraction(Dom::Frac(ring), numer, denom), &parent)
});
unary!(BOOL, "__bool__", |c, a| {
    if e::source_element(c, &a.value(0), true)?.is_some() {
        return super::fraction_element_general14::fracelement_dunder_bool(c, a);
    }
    let (_, owner) = receiver(c, &a.value(0))?;
    let storage = owner
        .lock()
        .map_err(|_| Error::Runtime("coefficient state poisoned".into()))?
        .storage
        .clone();
    let (numer, _) = e::fraction_parts(&storage)?.expect("fraction storage");
    let (_, coefficient) = e::snapshot_storage(&numer)?;
    Ok(Value::Bool(!coefficient.is_zero()))
});
unary!(NEG, "__neg__", |c, a| {
    if let Some(this) = e::source_element(c, &a.value(0), true)? {
        use crate::object::{attr, base};
        let constructor = attr::get(c, &this, "raw_new")?;
        let numer = crate::raw_ops::negate(c, &attr::get(c, &this, "numer")?)?;
        let denom = attr::get(c, &this, "denom")?;
        return base::construct(c, &constructor, vec![numer, denom], vec![]);
    }
    let (ring, owner) = receiver(c, &a.value(0))?;
    let (storage, parent) = {
        let o = owner
            .lock()
            .map_err(|_| Error::Runtime("coefficient state poisoned".into()))?;
        (o.storage.clone(), o.parent.clone())
    };
    let (numer, denom) = e::fraction_parts(&storage)?.expect("fraction storage");
    let (domain, coefficient) = e::snapshot_storage(&numer)?;
    let numer = e::storage(domain.clone(), domain.neg(&coefficient));
    e::value(&e::fraction(Dom::Frac(ring), numer, denom), &parent)
});
