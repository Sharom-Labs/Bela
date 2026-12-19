//! Exact typed scalar fragments of raw_ops; slot/fallback order stays base.
use crate::payload::{Attempt, BinaryOp, OperandSide, Payload, UnaryOp};
use crate::{Ctx, Result, Value, ValueExt};
pub fn compare(
    payload: &Payload,
    _c: &Ctx<'_>,
    other: &Value,
    op: crate::payload::CompareOp,
) -> Result<Attempt<Value>> {
    use crate::payload::CompareOp;
    use bela_polys::{
        domain::{Coef, Dom},
        ff::ComparisonNumber,
    };
    if !matches!(op, CompareOp::Eq | CompareOp::Ne) {
        return Ok(Attempt::Declined);
    }
    let value = crate::models::transport::value(payload);
    let Some(element) = crate::models::transport::elem(&value) else {
        return Ok(Attempt::Declined);
    };
    let (Dom::FF(field), Coef::Mod(residue)) = (&element.dom, &element.coef) else {
        return Ok(Attempt::Declined);
    };
    let number = match other {
        Value::Int(n) => ComparisonNumber::Integer(n.to_big()),
        Value::Bool(b) => ComparisonNumber::Integer(u8::from(*b).into()),
        Value::Float(f) => ComparisonNumber::Float(*f),
        _ => return Ok(Attempt::Declined),
    };
    let equal = field.equals_number(residue, &number);
    Ok(Attempt::Handled(Value::Bool(if op == CompareOp::Eq {
        equal
    } else {
        !equal
    })))
}

pub fn binary(
    payload: &Payload,
    c: &Ctx<'_>,
    b: &Value,
    op: BinaryOp,
    side: OperandSide,
) -> Result<Attempt<Value>> {
    let value = crate::models::transport::value(payload);
    let a = &value;
    // PythonMPQ's ordinary and reflected division keep the coefficient
    // carrier. Falling through to symbolic division erases that distinction.
    if op == BinaryOp::TrueDiv {
        use bela_polys::domain::{Coef, Dom};
        let ratio = |value: &Value| match value {
            Value::Int(n) => Some(num_rational::BigRational::from_integer(n.to_big())),
            Value::Bool(b) => Some(num_rational::BigRational::from_integer(u8::from(*b).into())),
            _ => crate::models::transport::elem(value).and_then(|e| match (&e.dom, &e.coef) {
                (Dom::QQ, Coef::Rat(q)) => Some(q.clone()),
                _ => None,
            }),
        };
        if let Some(e) = crate::models::transport::elem(a)
            && e.dom == Dom::QQ
            && let (Some(x), Some(y)) = (ratio(a), ratio(b))
        {
            use num_traits::{Signed, Zero};
            let (x, y) = if side == OperandSide::Left {
                (x, y)
            } else {
                (y, x)
            };
            if y.is_zero() {
                let message = if x.is_zero() {
                    if c.host.cpython_minor() >= 14 {
                        "division by zero".to_owned()
                    } else {
                        "integer division or modulo by zero".to_owned()
                    }
                } else {
                    format!("Zero divisor {}/0", if x.is_negative() { -1 } else { 1 })
                };
                return Err(bela_core::Error::ZeroDivision(message).into());
            }
            return Ok(Attempt::Handled(Value::element(&Dom::QQ, Coef::Rat(x / y))));
        }
    }
    if side != OperandSide::Left {
        return Ok(Attempt::Declined);
    }
    match op {
        BinaryOp::TrueDiv => {
            if let (Some(x), Some(y)) = (
                crate::models::transport::elem(&a),
                crate::models::transport::elem(&b),
            ) && x.dom == y.dom
                && matches!(x.dom, bela_polys::domain::Dom::EX(_))
            {
                let value = x
                    .dom
                    .exquo(&x.coef, &y.coef)
                    .map_err(|error| bela_core::Error::Polynomial(error.to_string()))?;
                return Ok(Attempt::Handled(Value::element(&x.dom, value)));
            }
            Ok(Attempt::Declined)
        }
        BinaryOp::Pow => {
            let Some(Value::Int(n)) = Some(b) else {
                return Ok(Attempt::Declined);
            };
            let exponent: usize = n.to_big().try_into().expect("natural exponent schema");
            if let Some(value) = crate::models::transport::elem(&(a)) {
                return (Ok(Value::element(
                    &value.dom,
                    value.dom.pow(&value.coef, exponent),
                )))
                .map(Attempt::Handled);
            }
            Ok(Attempt::Declined)
        }
        _ => Ok(Attempt::Declined),
    }
}
pub fn unary(payload: &Payload, _c: &Ctx<'_>, op: UnaryOp) -> Result<Attempt<Value>> {
    if op != UnaryOp::Neg {
        return Ok(Attempt::Declined);
    }
    let value = crate::models::transport::value(payload);
    if let Some(e) = crate::models::transport::elem(&(&value)) {
        return Ok(Attempt::Handled(Value::element(&e.dom, e.dom.neg(&e.coef))));
    }
    Ok(Attempt::Declined)
}
pub fn remainder_absent(payload: &Payload) -> bool {
    let value = crate::models::transport::value(payload);
    let v = &value;
    match &(v) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let e = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(e.dom, bela_polys::domain::Dom::QQ)
                } =>
        {
            let _ = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    }
}
