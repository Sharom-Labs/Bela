//! Original polynomial value metadata and its original late lookup slots.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::value::ValueAttrs;
use crate::payload::Payload;
use crate::{Ctx, CtxPolysExt, HostPolysExt, Result, Value, ValueExt};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
/// Old fraction-field members precede generic Domain methods in NativeHost.
/// Retiring the typed Value arm must not let the generic payload fast path
/// resolve Domain.new before that existing nominal override. Runtime Hosts
/// still own their ordinary attribute lookup.
pub fn domain_attribute(
    payload: &Payload,
    c: &Ctx<'_>,
    name: &str,
) -> Result<crate::payload::Attempt<Value>> {
    if c.host.exports_containers() {
        return Ok(crate::payload::Attempt::Declined);
    }
    let value = crate::models::transport::value(payload);
    Ok(
        match crate::ops::oldring_call22::attribute(&crate::protocols::native_ctx(), &value, name)?
        {
            Some(value) => crate::payload::Attempt::Handled(value),
            None => crate::payload::Attempt::Declined,
        },
    )
}

const FIELD: &[&str] = &["Field", "Ring", "Domain"];
const RING: &[&str] = &["Ring", "Domain"];
pub fn payload_mro(payload: &Payload) -> Vec<&'static str> {
    let value = crate::models::transport::value(payload);
    match &value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let p = crate::models::transport::POLY
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    p.pure
                } =>
        {
            let _ = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec!["PurePoly", "Poly", "Basic"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec!["Poly", "Basic"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, (_, false))) =>
        {
            let (_, false) = crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor")
            else {
                unreachable!("checked owner pattern")
            };
            vec!["PolyRing", "IPolys"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let d = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                let field = matches!(
                    d,
                    Dom::QQ
                        | Dom::QQ_I
                        | Dom::RR(_)
                        | Dom::CC(_)
                        | Dom::FF(_)
                        | Dom::Alg(_)
                        | Dom::Frac(_)
                        | Dom::EX(_)
                        | Dom::EXRAW(_)
                );
                if matches!(
                    d.agca(),
                    Some(
                        bela_polys::agca::AgcaRing::Global(_)
                            | bela_polys::agca::AgcaRing::Local(_)
                    )
                ) {
                    return vec![
                        crate::value::domain_class_name(d),
                        "PolynomialRingBase",
                        "Ring",
                        "CompositeDomain",
                        "Domain",
                    ];
                }
                std::iter::once(crate::value::domain_class_name(d))
                    .chain(if field { FIELD } else { RING }.iter().copied())
                    .collect()
            }
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let e = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(e.dom, Dom::Alg(_))
                } =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec!["ANP", "DomainElement"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let e = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(e.dom, Dom::FinExt(_))
                } =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec!["ExtensionElement", "DomainElement"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let e = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(e.dom.agca(), Some(bela_polys::agca::AgcaRing::Quot(_)))
                } =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec!["QuotientRingElement", "DomainElement"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec!["DomainElement"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec![p.class_name(), "DMP"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::ANP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec!["ANP", "DomainElement"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec!["DomainMatrix"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let rep = crate::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                if rep.is_dense() {
                    vec!["DDM", "list"]
                } else {
                    vec!["SDM", "dict"]
                }
            }
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec!["ModuleImplementedIdeal", "Ideal", "IntegerPowerable"]
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = crate::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            match crate::ops::polys::agca::module_type(m).0 {
                "FreeModulePolyRing" => vec!["FreeModulePolyRing", "FreeModule", "Module"],
                "FreeModuleQuotientRing" => vec!["FreeModuleQuotientRing", "FreeModule", "Module"],
                "SubModulePolyRing" => vec!["SubModulePolyRing", "SubModule", "Module"],
                "SubModuleQuotientRing" => vec!["SubModuleQuotientRing", "SubModule", "Module"],
                "SubQuotientModule" => vec!["SubQuotientModule", "SubModule", "Module"],
                "QuotientModule" => vec!["QuotientModule", "Module"],
                _ => vec!["Module"],
            }
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            vec![e.class_name(), "ModuleElement"]
        }
        _ => Vec::new(),
    }
}
fn domain_constant(c: &Ctx<'_>, v: &Value, n: i64) -> Result<Value> {
    let __n16_source_62 = v;
    let Some(_) = crate::models::transport::domain(&__n16_source_62) else {
        return Err(bela_core::Error::Type("a domain constant of a non-domain".into()).into());
    };
    let convert = crate::ops::find("Domain.convert").ok_or_else(|| {
        bela_core::Error::Unsupported("Domain.convert is not a shared operation".into())
    })?;
    let bound = crate::bind(
        convert,
        vec![v.clone(), Value::int(n)],
        std::iter::empty::<(&str, Value)>(),
    )?;
    convert.run(c, &bound)
}

/// `q.numerator` / `q.denominator` of an integer or rational element.
fn element_part(v: &Value, numerator: bool) -> Result<Value> {
    use bela_polys::domain::Coef;
    let __n16_source_79 = v;
    let Some(e) = crate::models::transport::elem(&__n16_source_79) else {
        return Err(bela_core::Error::Type("a numerator of a non-element".into()).into());
    };
    Ok(match (&e.coef, numerator) {
        (Coef::Int(n), true) => Value::Int(n.clone().into()),
        (Coef::Int(_), false) => Value::int(1),
        (Coef::Rat(q), true) => match e.rational_source.boolean_numerator {
            Some(value) => Value::Bool(value),
            None => Value::Int(q.numer().clone().into()),
        },
        (Coef::Rat(q), false) => Value::Int(q.denom().clone().into()),
        _ => {
            let which = if numerator {
                "numerator"
            } else {
                "denominator"
            };
            return Err(bela_core::Error::Attribute(format!(
                "'{}' object has no attribute '{which}'",
                crate::elements::type_name(&e)
            ))
            .into());
        }
    })
}

fn core_poly(c: &Ctx<'_>, v: &Value) -> Result<bela_polytools::poly::Poly> {
    c.poly_of(v)?
        .map(|(poly, _)| poly)
        .ok_or_else(|| bela_core::Error::Type("a Poly attribute of a non-Poly".into()).into())
}

/// `Poly.rep`: its dense `DMP` (level and domain travel with it).
fn poly_rep(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let p = core_poly(c, v)?;
    Ok(Value::DensePolynomial(std::sync::Arc::new(
        crate::dense_polynomial::DensePolynomialValue {
            rep: p.rep.clone(),
            lev: p.gens.len().saturating_sub(1),
            dom: p.dom.clone(),
            raw_rep: None,
            source: None,
        },
    )))
}

/// `Domain.gens` of an old-style polynomial ring (`QQ.old_poly_ring(x)`):
/// its generator symbols.
fn domain_gens(_: &Ctx<'_>, v: &Value) -> Result<Value> {
    use bela_polys::agca::AgcaRing;
    use bela_polys::domain::Dom;
    let ring = match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, Dom::Agca(_))) =>
        {
            let Dom::Agca(r) = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor")
            else {
                unreachable!("checked owner pattern")
            };
            match r.as_ref() {
                AgcaRing::Global(o) | AgcaRing::Local(o) | AgcaRing::Frac(o) => {
                    Some(o.ring.clone())
                }
                AgcaRing::Quot(_) => None,
            }
        }
        _ => None,
    };
    let ring = ring.ok_or_else(|| {
        bela_core::Error::Attribute(format!(
            "'{}' object has no attribute 'gens'",
            v.builtin_type_name().unwrap_or("Domain")
        ))
    })?;
    Ok(Value::Tuple(
        ring.symbols
            .iter()
            .map(|g| Value::Expr(bela_polytools::bridge::gen_expr(g)))
            .collect(),
    ))
}

/// `Domain.dtype` of native integer and old polynomial/fraction domains. The
/// element class (`DMP` for `GlobalPolynomialRing`, `DMF` for
/// `GeneralizedPolynomialRing` and the old `FractionField`), a class value
/// that `isinstance` tests natively.
fn domain_dtype(_: &Ctx<'_>, v: &Value) -> Result<Value> {
    use bela_polys::agca::AgcaRing;
    use bela_polys::domain::Dom;
    let name = match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, Dom::ZZ)) =>
        {
            let Dom::ZZ = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor")
            else {
                unreachable!("checked owner pattern")
            };
            Some("int")
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, Dom::Agca(_))) =>
        {
            let Dom::Agca(r) = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor")
            else {
                unreachable!("checked owner pattern")
            };
            match r.as_ref() {
                AgcaRing::Global(_) => Some("DMP"),
                AgcaRing::Local(_) | AgcaRing::Frac(_) => Some("DMF"),
                AgcaRing::Quot(_) => None,
            }
        }
        _ => None,
    };
    let name = name.ok_or_else(|| {
        bela_core::Error::Attribute(format!(
            "'{}' object has no attribute 'dtype'",
            v.builtin_type_name().unwrap_or("Domain")
        ))
    })?;
    Ok(Value::Class(name.into()))
}
pub static BUILTIN: &[ValueAttrs] = &[
    ValueAttrs {
        class: "Domain",
        attrs: &[
            ("zero", |c, v| domain_constant(c, v, 0)),
            ("one", |c, v| domain_constant(c, v, 1)),
            ("gens", domain_gens),
            ("dtype", domain_dtype),
        ],
    },
    ValueAttrs {
        class: "Poly",
        attrs: &[
            ("rep", poly_rep),
            ("gens", |c, v| {
                Ok(Value::Tuple(
                    core_poly(c, v)?
                        .gens
                        .iter()
                        .cloned()
                        .map(Value::Expr)
                        .collect(),
                ))
            }),
            ("domain", |c, v| {
                Ok(Value::Domain(core_poly(c, v)?.dom.clone()))
            }),
        ],
    },
    ValueAttrs {
        class: "DomainElement",
        attrs: &[
            ("numerator", |_, v| element_part(v, true)),
            ("denominator", |_, v| element_part(v, false)),
        ],
    },
];
pub fn late_attribute(c: &Ctx<'_>, v: &Value, name: &str) -> Result<Option<Value>> {
    // Existing shared mathematical storage already implements the domain-
    // element protocol. Its immutable metadata is the same as the primitive
    // leaf's; do not introduce another storage-type dispatch/profile here.
    // Methods remain bound to their original owner, never to a snapshot.
    if matches!(v, Value::Shared(_))
        && let Some((domain, coefficient)) = c.host.domain_element(v)?
    {
        let leaf = Value::element(&domain, coefficient);
        if let Some(get) = crate::object::value::attribute_getter(&leaf, name) {
            return get(c, &leaf).map(Some);
        }
    }
    if matches!(v, Value::Shared(_))
        && let Some((ring, field)) = c.poly_ring(v)?
    {
        let leaf = Value::Ring(ring, field);
        if let Some(get) = crate::object::value::attribute_getter(&leaf, name) {
            return get(c, &leaf).map(Some);
        }
    }
    Ok(None)
}
