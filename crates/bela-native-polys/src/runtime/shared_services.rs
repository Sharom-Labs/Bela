//! Current Shared monomial/element defaults, retaining the actual Host.
use crate::payload::Attempt;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{Host, Result, Value};
pub fn service(v: &Value, host: &dyn Host, key: &str, args: &[Value]) -> Result<Attempt<Value>> {
    if let Attempt::Handled(value) =
        crate::runtime::matrix_services::host_service(v, host, key, args)?
    {
        return Ok(Attempt::Handled(value));
    }
    match key {
        "sequence_len" => {
            if let Value::Shared(object) = v
                && let Some(exponents) =
                    crate::ops::polys::monomial_objects::exponent_sequence(object)?
            {
                let _guard = crate::ops::polys::monomial_objects::ProtocolGuard::enter()?;
                return host.sequence_len(&exponents).map(|length| {
                    Attempt::Handled(Value::Int(num_bigint::BigInt::from(length).into()))
                });
            }
            Ok(Attempt::Declined)
        }
        "sequence_item" => {
            let i: usize = args[0]
                .as_int()
                .expect("index schema")
                .to_big()
                .try_into()
                .expect("usize schema");
            if let Value::Shared(object) = v
                && let Some(exponents) =
                    crate::ops::polys::monomial_objects::exponent_sequence(object)?
            {
                let _guard = crate::ops::polys::monomial_objects::ProtocolGuard::enter()?;
                return host.sequence_item(&exponents, i).map(Attempt::Handled);
            }
            Ok(Attempt::Declined)
        }
        "iter_items" => {
            let sequence = matches!(args[0], Value::Bool(true));
            if let Value::Shared(object) = v
                && let Some(exponents) =
                    crate::ops::polys::monomial_objects::exponent_sequence(object)?
            {
                let _guard = crate::ops::polys::monomial_objects::ProtocolGuard::enter()?;
                return (match exponents {
                    Value::List(items) | Value::Tuple(items) => Ok(Some(items)),
                    v => host.iter_items(&v, sequence),
                })
                .map(|items| Attempt::Handled(items.map(Value::List).unwrap_or(Value::None)));
            }
            Ok(Attempt::Declined)
        }
        "truthy_shared" => {
            if let Value::Shared(object) = v {
                if let Some(exponents) =
                    crate::ops::polys::monomial_objects::exponent_sequence(object)?
                {
                    return Ok(Attempt::Handled(Value::Bool(
                        crate::Host::sequence_len(&crate::NativeHost, &exponents)? != 0,
                    )));
                }
                if let Some((_, coefficient)) = crate::ops::polys::element_state::read(v)? {
                    return Ok(Attempt::Handled(Value::Bool(!coefficient.is_zero())));
                }
            }
            Ok(Attempt::Declined)
        }
        _ => Ok(Attempt::Declined),
    }
}
