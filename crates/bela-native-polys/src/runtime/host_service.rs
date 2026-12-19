//! Exact typed branches of context-free Host defaults.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::payload::{Attempt, Payload};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{Host, Result, Value, ValueExt};
use std::sync::Arc;
pub fn service(
    payload: &Payload,
    host: &dyn Host,
    key: &str,
    args: &[Value],
) -> Result<Attempt<Value>> {
    let value = crate::models::transport::value(payload);
    let v = &value;
    let value = v;
    if matches!(key, "matrix_rep_metadata" | "matrix_rep_entry") {
        return crate::runtime::matrix_services::host_service(v, host, key, args);
    }
    match key {
        "type_repr" => match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::AGCA_MODULE
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let m = crate::models::transport::AGCA_MODULE
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Attempt::Handled(Value::str(&{
                    format!("<class '{}'>", crate::ops::polys::agca::module_type(m).1)
                })))
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::AGCA_IDEAL
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::AGCA_IDEAL
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Attempt::Handled(Value::str({
                    "<class 'sympy.polys.agca.ideals.ModuleImplementedIdeal'>".into()
                })))
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let e = crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Attempt::Handled(Value::str(&crate::elements::type_repr(
                    &e,
                ))))
            }
            _ => Ok(Attempt::Declined),
        },
        "type_name" => match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let e = crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Attempt::Handled(Value::str(&crate::elements::type_name(
                    &e,
                ))))
            }
            _ => Ok(Attempt::Declined),
        },
        "native_node_class" => match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let element = crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Attempt::Handled(Value::str(&crate::elements::type_name(
                    &element,
                ))))
            }
            _ => Ok(Attempt::Declined),
        },
        "get_attr.early" => {
            let name = args[0].as_str().expect("attribute name schema");
            if let Some(m) = crate::models::transport::domain_matrix(&(v)) {
                if name == "domain" {
                    return Ok(Attempt::Handled(Value::Domain(m.dom().clone())));
                }
            }
            Ok(Attempt::Declined)
        }
        "get_attr.dense" => {
            let name = args[0].as_str().expect("attribute name schema");
            if let Some(f) = crate::models::transport::dense_polynomial(&(v)) {
                match name {
                    "__class__" => {
                        return Ok(Attempt::Handled(Value::Class(f.class_name().into())));
                    }
                    "dom" => return Ok(Attempt::Handled(Value::Domain(f.dom.clone()))),
                    "lev" => return Ok(Attempt::Handled(Value::int_u64(f.lev as u64))),
                    _ => {}
                }
            }
            Ok(Attempt::Declined)
        }
        "get_attr.agca" => {
            let name = args[0].as_str().expect("attribute name schema");
            if let Some(m) = crate::models::transport::agca_module(&(v)) {
                match name {
                    "dtype" => {
                        return Ok(Attempt::Handled(Value::Class(
                            if m.is_quotient_like() {
                                "QuotientModuleElement"
                            } else {
                                "FreeModuleElement"
                            }
                            .into(),
                        )));
                    }
                    "ring" => return Ok(Attempt::Handled(Value::Domain(m.ring.clone()))),
                    "container" => {
                        if let Some(s) = m.sub() {
                            return Ok(Attempt::Handled(Value::AgcaModule(s.container.clone())));
                        }
                    }
                    "base" => {
                        if let bela_polys::agca::ModKind::Quotient { base, .. } = &m.kind {
                            return Ok(Attempt::Handled(Value::AgcaModule(base.clone())));
                        }
                    }
                    "rank" => {
                        return Ok(Attempt::Handled(Value::Int(
                            num_bigint::BigInt::from(m.rank).into(),
                        )));
                    }
                    _ => {}
                }
            }
            Ok(Attempt::Declined)
        }
        "instance_class_name" => {
            if let Some(element) = crate::models::transport::elem(&(value)) {
                return Ok(Attempt::Handled(Value::str(&crate::elements::type_name(
                    &element,
                ))));
            }
            Ok(Attempt::Declined)
        }
        "type_mro_names" => {
            if let Some(element) = crate::models::transport::elem(&(value)) {
                let name = crate::elements::type_name(&element);
                return Ok(Attempt::Handled(Value::List(
                    (if name == "PolyElement" {
                        vec![name, "dict".into(), "object".into()]
                    } else {
                        vec![name, "object".into()]
                    })
                    .into_iter()
                    .map(|s| Value::str(&s))
                    .collect(),
                )));
            }
            Ok(Attempt::Declined)
        }
        "instance_of.named" => {
            let class = &args[0];
            if let Value::Class(name) = class {
                if let Some(e) = crate::models::transport::agca_element(&(value)) {
                    return Ok(Attempt::Handled(Value::Bool(
                        name.as_ref() == "ModuleElement" || name.as_ref() == e.class_name(),
                    )));
                }
                if matches!(name.as_ref(), "DMP" | "DMF") {
                    return Ok(Attempt::Handled(Value::Bool(match value {
                        Value::Payload(__n16_payload_0)
                            if crate::models::transport::ELEM
                                .borrow(&__n16_payload_0)
                                .is_some() =>
                        {
                            let e = crate::models::transport::ELEM
                                .borrow(&__n16_payload_0)
                                .expect("checked descriptor");
                            match e.dom.agca() {
                                Some(bela_polys::agca::AgcaRing::Global(_)) => {
                                    name.as_ref() == "DMP"
                                }
                                Some(
                                    bela_polys::agca::AgcaRing::Local(_)
                                    | bela_polys::agca::AgcaRing::Frac(_),
                                ) => name.as_ref() == "DMF",
                                _ => {
                                    let t = crate::elements::type_name(&e);
                                    t == name.as_ref()
                                        || (name.as_ref() == "DMP" && t.starts_with("DMP_"))
                                }
                            }
                        }
                        Value::Payload(__n16_payload_0)
                            if crate::models::transport::DENSE_POLYNOMIAL
                                .borrow(&__n16_payload_0)
                                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
                        {
                            let _ = crate::models::transport::DENSE_POLYNOMIAL
                                .borrow(&__n16_payload_0)
                                .expect("checked descriptor");
                            name.as_ref() == "DMP"
                        }
                        _ => false,
                    })));
                }
            }
            Ok(Attempt::Declined)
        }
        "same_object" => {
            let a = v;
            let b = &args[0];
            match (a, b) {
                (Value::Payload(__n16_payload_0), Value::Payload(__n16_payload_1))
                    if crate::models::transport::DENSE_POLYNOMIAL
                        .borrow(&__n16_payload_0)
                        .is_some()
                        && crate::models::transport::DENSE_POLYNOMIAL
                            .borrow(&__n16_payload_1)
                            .is_some() =>
                {
                    let a = crate::models::transport::DENSE_POLYNOMIAL
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    let b = crate::models::transport::DENSE_POLYNOMIAL
                        .borrow(&__n16_payload_1)
                        .expect("checked descriptor");
                    Ok(Attempt::Handled(Value::Bool(Arc::ptr_eq(&a, &b))))
                }
                (Value::Payload(__n16_payload_0), Value::Payload(__n16_payload_1))
                    if crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .is_some()
                        && crate::models::transport::ELEM
                            .borrow(&__n16_payload_1)
                            .is_some() =>
                {
                    let a = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    let b = crate::models::transport::ELEM
                        .borrow(&__n16_payload_1)
                        .expect("checked descriptor");
                    Ok(Attempt::Handled(Value::Bool(Arc::ptr_eq(&a, &b))))
                }
                (Value::Payload(__n16_payload_0), Value::Payload(__n16_payload_1))
                    if crate::models::transport::AGCA_MODULE
                        .borrow(&__n16_payload_0)
                        .is_some()
                        && crate::models::transport::AGCA_MODULE
                            .borrow(&__n16_payload_1)
                            .is_some() =>
                {
                    let x = crate::models::transport::AGCA_MODULE
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    let y = crate::models::transport::AGCA_MODULE
                        .borrow(&__n16_payload_1)
                        .expect("checked descriptor");
                    Ok(Attempt::Handled(Value::Bool(Arc::ptr_eq(x, y))))
                }
                (Value::Payload(__n16_payload_0), Value::Payload(__n16_payload_1))
                    if crate::models::transport::AGCA_ELEMENT
                        .borrow(&__n16_payload_0)
                        .is_some()
                        && crate::models::transport::AGCA_ELEMENT
                            .borrow(&__n16_payload_1)
                            .is_some() =>
                {
                    let x = crate::models::transport::AGCA_ELEMENT
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    let y = crate::models::transport::AGCA_ELEMENT
                        .borrow(&__n16_payload_1)
                        .expect("checked descriptor");
                    Ok(Attempt::Handled(Value::Bool(Arc::ptr_eq(x, y))))
                }
                _ => Ok(Attempt::Declined),
            }
        }
        "iterator.matrix_rep" => match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::MATRIX_REP
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let rep = crate::models::transport::MATRIX_REP
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                ({
                    // A closed immutable mathematical leaf's container data;
                    // mutable DDM/SDM owners use their actual container above.
                    let values = if rep.is_dense() {
                        crate::ops::polys::matrixrep::rows(&rep)
                    } else {
                        Value::List(
                            rep.to_sparse()
                                .a
                                .keys()
                                .map(|i| Value::int(*i as i64))
                                .collect(),
                        )
                    };
                    host.iterator(&values)
                })
                .map(Attempt::Handled)
            }
            _ => Ok(Attempt::Declined),
        },
        "iterable.agca" => match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::AGCA_ELEMENT
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let e = crate::models::transport::AGCA_ELEMENT
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Attempt::Handled(Value::Bool(
                    e.kind == crate::ModuleElementKind::Free,
                )))
            }
            _ => Ok(Attempt::Declined),
        },
        "get_attr.oldring" => {
            let name = args[0].as_str().expect("attribute name schema");
            match crate::ops::oldring_call22::attribute(&crate::protocols::native_ctx(), v, name)? {
                Some(value) => Ok(Attempt::Handled(value)),
                None => Ok(Attempt::Declined),
            }
        }
        _ => Ok(Attempt::Declined),
    }
}
