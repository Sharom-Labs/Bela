//! Current native polynomial hashing; generic numeric primitives stay base.
use crate::payload::Payload;
use crate::value_hash::hash_value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{NativeError, Result, Value};
use std::hash::{Hash, Hasher};
use bela_core::python_hash::tuple_hash_values;
pub fn domain(domain: &bela_polys::domain::Dom) -> i64 {
    use bela_polys::domain::Dom;
    let kind = match domain {
        Dom::ZZ => "ZZ",
        Dom::QQ => "QQ",
        Dom::FF(_) => "FF",
        Dom::ZZ_I => "ZZ_I",
        Dom::QQ_I => "QQ_I",
        Dom::RR(_) => "RR",
        Dom::CC(_) => "CC",
        Dom::EX(_) => "EX",
        Dom::EXRAW(_) => "EXRAW",
        Dom::Alg(_) => "Alg",
        Dom::Poly(_) => "Poly",
        Dom::Frac(_) => "Frac",
        Dom::FinExt(_) => "FinExt",
        Dom::Agca(ring) => match **ring {
            bela_polys::agca::AgcaRing::Global(_) => "GlobalPoly",
            bela_polys::agca::AgcaRing::Local(_) => "LocalPoly",
            bela_polys::agca::AgcaRing::Frac(_) => "OldFrac",
            bela_polys::agca::AgcaRing::Quot(_) => "Quot",
        },
    };
    let mut state = std::collections::hash_map::DefaultHasher::new();
    kind.hash(&mut state);
    domain.hash(&mut state);
    (state.finish() >> 2) as i64
}
pub fn payload_hash(payload: &Payload, _: &crate::Ctx<'_>) -> Result<i64> {
    let v = crate::models::transport::value(payload);
    let value = &v;
    Ok(match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let domain = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            self::domain(domain)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let element = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            match &element.coef {
                bela_polys::domain::Coef::Int(value) => {
                    hash_value(&Value::Int(value.clone().into()))?
                }
                bela_polys::domain::Coef::Rat(value) => crate::context::hashing::rational(value),
                bela_polys::domain::Coef::Real(value, _) => crate::context::hashing::binary_float(
                    value.sign,
                    &value.man,
                    value.exp.rem_euclid((1_i64 << 61) - 2),
                    value.bc,
                ),
                bela_polys::domain::Coef::Cplx(value, _) => {
                    let real = &value.0;
                    let imag = &value.1;
                    let hash = crate::context::hashing::binary_float(
                        real.sign,
                        &real.man,
                        real.exp.rem_euclid((1_i64 << 61) - 2),
                        real.bc,
                    )
                    .wrapping_add(1000003_i64.wrapping_mul(
                        crate::context::hashing::binary_float(
                            imag.sign,
                            &imag.man,
                            imag.exp.rem_euclid((1_i64 << 61) - 2),
                            imag.bc,
                        ),
                    ));
                    if hash == -1 { -2 } else { hash }
                }
                bela_polys::domain::Coef::GInt(value) => tuple_hash_values([
                    hash_value(&Value::Int(value.0.clone().into()))?,
                    hash_value(&Value::Int(value.1.clone().into()))?,
                ]),
                bela_polys::domain::Coef::GRat(value) => tuple_hash_values([
                    crate::context::hashing::rational(&value.0),
                    crate::context::hashing::rational(&value.1),
                ]),
                bela_polys::domain::Coef::Mod(value)
                    if matches!(element.dom, bela_polys::domain::Dom::FF(_)) =>
                {
                    let bela_polys::domain::Dom::FF(domain) = &element.dom else {
                        unreachable!()
                    };
                    tuple_hash_values([
                        hash_value(&Value::Int(value.clone().into()))?,
                        hash_value(&Value::Int(domain.p.clone().into()))?,
                    ])
                }
                _ => crate::context::hashing::structured(&(
                    element.dom.clone(),
                    element.coef.clone(),
                )),
            }
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let (ring, _) = crate::models::transport::RING
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            crate::context::hashing::structured(ring)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                let op = &crate::ops::polys::dmp::presentation::HASH;
                let args = crate::bind(op, vec![value.clone()], Vec::<(String, Value)>::new())?;
                let core = bela_core::Context::global();
                let Value::Int(hash) = op.run(&crate::Ctx::new(core, &crate::NativeHost), &args)?
                else {
                    unreachable!("shared dense hash returns an integer")
                };
                hash.to_i64().expect("runtime hash fits i64")
            }
        }
        _ => {
            return Err(NativeError::Core(bela_core::Error::Unsupported(format!(
                "hashing native {} values",
                value.builtin_type_name().unwrap_or("object")
            ))));
        }
    })
}
pub fn expression_hash(e: &bela_core::Expr) -> Option<i64> {
    bela_polytools::pure_canonical(e).map(|canonical| {
        let h = canonical.structural_hash() as i64;
        if h == -1 { -2 } else { h }
    })
}
