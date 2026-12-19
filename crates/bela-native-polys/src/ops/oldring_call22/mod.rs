//! Source domain calls and canonical old-fraction-field owner metadata.
use crate::object::{attr, base, callable};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::{
    agca::AgcaRing,
    domain::{Coef, Dom},
};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub static DOMAIN_DUNDER_CALL: Op = Op::method(
    "Domain.__call__",
    "sympy.polys.domains.domain.Domain.__call__",
    "Domain",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| attr::call(c, &a.value(0), "new", a.varargs.clone()),
)
.borrow_objects();

/// PRIVATE_FUNCTIONS: actual native old-field metadata, not an element profile.
fn fraction_ring(value: &Value) -> Result<&bela_polys::agca::OldRing> {
    if let Some(domain) = crate::models::transport::domain(&(value))
        && let Some(AgcaRing::Frac(ring)) = domain.agca()
    {
        return Ok(ring);
    }
    Err(Error::Attribute("old fraction field metadata required".into()).into())
}
/// PRIVATE_FUNCTIONS: expose the existing nominal DMF constructor identity.
fn dtype(_c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    fraction_ring(owner)?;
    Ok(Value::ClassIdentity(
        super::polys::dmf_object9::CLASS.identity(),
    ))
}
/// PRIVATE_FUNCTIONS: publish the actual old-field generator tuple.
fn gens(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    let ring = fraction_ring(owner)?;
    Ok(Value::Tuple(
        ring.ring
            .symbols
            .iter()
            .map(|symbol| Value::Expr(c.core.gen_expr(symbol)))
            .collect(),
    ))
}
/// PRIVATE_FUNCTIONS: native old/new fraction fields have the same short
/// class name but different defining namespaces. Resolve the actual old
/// field's members, not the new field's operation-name aliases. Hosted
/// owners retain ordinary runtime lookup; no mathematics runs here.
pub fn attribute(c: &Ctx<'_>, owner: &Value, name: &str) -> Result<Option<Value>> {
    if !(match &(owner) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let domain = crate::models::transport::DOMAIN
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(domain.agca(), Some(AgcaRing::Frac(_)))
                } =>
        {
            let _ = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    }) {
        return Ok(None);
    }
    if let Some(operation) =
        crate::ops::methods_of("OldFractionField").find(|operation| operation.short_name() == name)
    {
        return Ok(Some(callable::bound(owner.clone(), operation)));
    }
    match name {
        "dtype" => dtype(c, owner).map(Some),
        "gens" => gens(c, owner).map(Some),
        _ => Ok(None),
    }
}
crate::register_ops! { DOMAIN_DUNDER_CALL }

/// PRIVATE_FUNCTIONS: publish computed old-field coefficients through their
/// real dtype constructor. Dense lists are constructor arguments, never the
/// public result or a substitute owner. Runtime owners retain their paths.
pub fn old_fraction_value(
    c: &Ctx<'_>,
    owner: &Value,
    domain: &Dom,
    coefficient: &Coef,
) -> Result<Option<Value>> {
    let Some(AgcaRing::Frac(ring)) = domain.agca() else {
        return Ok(None);
    };
    let Coef::Frac(fraction) = coefficient else {
        return Ok(None);
    };
    let level = ring.ring.symbols.len() - 1;
    let dense = |polynomial: &bela_polys::rings::SPoly| {
        crate::dense_polynomial::DensePolynomialValue {
            rep: polynomial.to_dense(),
            lev: level,
            dom: ring.dom.clone(),
            raw_rep: None,
            source: None,
        }
        .to_list()
    };
    let data = Value::Tuple(vec![dense(&fraction.numer), dense(&fraction.denom)]);
    let constructor = attr::get(c, owner, "dtype")?;
    let ground = attr::get(c, owner, "dom")?;
    Ok(Some(base::construct(
        c,
        &constructor,
        vec![
            data,
            ground,
            Value::Int(num_bigint::BigInt::from(level).into()),
        ],
        vec![],
    )?))
}
