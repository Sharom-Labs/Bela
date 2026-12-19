//! Fraction sort/comparison and constructor-argument wrappers.
//! Scaffolded with just new-op --class sympy.polys.fields.FracElement.
pub use super::fraction_element_general14::{
    FRACELEMENT_CMP, FRACELEMENT_DUNDER_GE, FRACELEMENT_DUNDER_GETNEWARGS, FRACELEMENT_DUNDER_GT,
    FRACELEMENT_DUNDER_LE, FRACELEMENT_DUNDER_LT, FRACELEMENT_SORT_KEY,
};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    Ctx, Result, Value,
    object::{attr, instance},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_polys::domain::{Coef, Dom};

/// A source representation at the intrinsic mathematical boundary, not a
/// profile of caller fields. Runtime/general owners remain authoritative.
pub fn source_owner(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if c.host.exports_containers()
        || instance::of(&value).is_some()
        || !(match &(value) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            Value::Shared(_) => true,
            _ => false,
        })
    {
        return Ok(value);
    }
    let Some((Dom::Frac(ring), coefficient)) = crate::elements::element_of(c, &value)? else {
        return Ok(value);
    };
    let values = if matches!(value, Value::Shared(_)) {
        let get = |name: &str| {
            let op = &super::element_state::FRAC_GET;
            let args = crate::bind(
                op,
                vec![value.clone(), Value::str(name)],
                Vec::<(String, Value)>::new(),
            )?;
            op.run(c, &args)
        };
        [get("field")?, get("numer")?, get("denom")?]
    } else {
        let domain = Dom::Poly(ring.clone());
        let (numer, denom) = match coefficient {
            Coef::Frac(f) => (
                Coef::Poly(Arc::new(f.numer.clone())),
                Coef::Poly(Arc::new(f.denom.clone())),
            ),
            Coef::BigFrac(f) => (
                bela_polys::domain::wide::pack_polynomial(f.numer.clone()),
                bela_polys::domain::wide::pack_polynomial(f.denom.clone()),
            ),
            _ => unreachable!("fraction mathematical coefficient"),
        };
        [
            super::parents::value(ring, true),
            Value::element(&domain, numer),
            Value::element(&domain, denom),
        ]
    };
    let spec = &super::fraction_element_general14::CLASS;
    let owner = Value::Shared(instance::new(spec, spec.identity()).object());
    for (name, value) in ["field", "numer", "denom"].into_iter().zip(values) {
        attr::set(c, &owner, name, value)?;
    }
    Ok(owner)
}
crate::register_ops! {
    FRACELEMENT_SORT_KEY, FRACELEMENT_CMP, FRACELEMENT_DUNDER_LT,
    FRACELEMENT_DUNDER_LE, FRACELEMENT_DUNDER_GT, FRACELEMENT_DUNDER_GE,
    FRACELEMENT_DUNDER_GETNEWARGS,
}
