//! Intrinsic real/complex runtime comparisons, without changing DMP policy.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{NativeError, Result, Value};
use std::borrow::Cow;
use bela_core::Error;
use bela_mp::mpf::{self as mp, Mpf, Rnd};
use bela_polys::domain::Coef;

fn real(value: &Value) -> bool {
    match &(value) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow_data(&__n16_payload_0)
                .is_some()
                && {
                    let element = crate::models::transport::ELEM
                        .borrow_data(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(element.coef, Coef::Real(_, _))
                } =>
        {
            let _ = crate::models::transport::ELEM
                .borrow_data(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    }
}
fn complex(value: &Value) -> Option<&bela_mp::mpc::Mpc> {
    let __n16_source_11 = value;
    let Some(element) = crate::models::transport::ELEM.data(&__n16_source_11) else {
        return None;
    };
    let Coef::Cplx(value, _) = &element.coef else {
        return None;
    };
    Some(value)
}
fn real_operand(value: &Value) -> Option<Cow<'_, Mpf>> {
    Some(match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow_data(&__n16_payload_0)
                .is_some() =>
        {
            let element = crate::models::transport::ELEM
                .borrow_data(&__n16_payload_0)
                .expect("checked descriptor");
            match &element.coef {
                Coef::Real(value, _) => Cow::Borrowed(value),
                _ => return None,
            }
        }
        Value::Int(value) => Cow::Owned(mp::from_int(value.to_big(), 0, Rnd::Nearest)),
        Value::Bool(value) => Cow::Owned(mp::from_int(u8::from(*value), 0, Rnd::Nearest)),
        Value::Float(value) => Cow::Owned(mp::from_float(*value, 0, Rnd::Nearest)),
        _ => return None,
    })
}

pub fn equal(a: &Value, b: &Value) -> Option<bool> {
    match (complex(a), complex(b)) {
        (Some(a), Some(b)) => return Some(mp::mpf_eq(&a.0, &b.0) && mp::mpf_eq(&a.1, &b.1)),
        (Some(a), None) => {
            return real_operand(b).map(|b| mp::mpf_eq(&a.0, &b) && mp::mpf_eq(&a.1, &Mpf::zero()));
        }
        (None, Some(b)) => {
            return real_operand(a).map(|a| mp::mpf_eq(&a, &b.0) && mp::mpf_eq(&b.1, &Mpf::zero()));
        }
        _ => {}
    }
    if !real(a) && !real(b) {
        return None;
    }
    let (a, b) = (real_operand(a)?, real_operand(b)?);
    Some(mp::mpf_eq(&a, &b))
}

pub fn compare(op: &str, a: &Value, b: &Value) -> Option<Result<bool>> {
    let (ac, bc) = (complex(a).is_some(), complex(b).is_some());
    if ac || bc {
        // Preserve mpmath's actual asymmetric rich-comparison protocol:
        // mpf's direct slot tries to unpack mpc; mpc has no __lt__ slot.
        let message = if real(a) || ac && real(b) && op == "<" {
            Some("cannot unpack non-iterable mpc object")
        } else if ac && op != "<" || bc && op != ">" {
            Some("no ordering relation is defined for complex numbers")
        } else {
            None // ordinary runtime reflected-slot TypeError
        };
        return message.map(|text| Err(NativeError::Core(Error::Type(text.into()))));
    }
    if !real(a) && !real(b) {
        return None;
    }
    let (a, b) = (real_operand(a)?, real_operand(b)?);
    Some(Ok(match op {
        "<" => mp::mpf_lt(&a, &b),
        "<=" => mp::mpf_le(&a, &b),
        ">" => mp::mpf_gt(&a, &b),
        _ => mp::mpf_ge(&a, &b),
    }))
}
