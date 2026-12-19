//! Live identity-set traversal and equivalent-circuit membership.
use crate::error::NativeError;
use crate::object::{iter, set, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
fn membership(c: &Ctx<'_>, values: &Value, query: &Value) -> Result<bool> {
    // Bare ABI snapshots are data, not class-backed set instances. Project
    // them onto the existing owned set implementation, retaining hash rules.
    let result = match values {
        Value::Set(items) | Value::FrozenSet(items) => {
            let flavor = if matches!(values, Value::Set(_)) {
                set::Flavor::Set
            } else {
                set::Flavor::FrozenSet
            };
            let state = set::from_items(c, flavor, items.clone())?;
            set::contains(c, &state, query)
        }
        _ => slot::contains(c, values, query),
    };
    match result {
        Err(NativeError::Core(Error::Type(message)))
            if !c.host.exports_containers()
                && c.host.cpython_minor() >= 14
                && (matches!(values, Value::Set(_) | Value::FrozenSet(_))
                    || set::of(values).is_some())
                && message == format!("unhashable type: '{}'", c.host.type_name(query)) =>
        {
            Err(Error::Type(format!(
                "cannot use '{}' as a set element ({message})",
                c.host.type_name(query)
            ))
            .into())
        }
        Err(NativeError::Core(Error::Type(message)))
            if !c.host.exports_containers()
                && c.host.cpython_minor() >= 14
                && message
                    == format!(
                        "argument of type '{}' is not iterable",
                        c.host.type_name(values)
                    ) =>
        {
            Err(Error::Type(format!(
                "argument of type '{}' is not a container or iterable",
                c.host.type_name(values)
            ))
            .into())
        }
        other => other,
    }
}
fn is_degenerate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let identities = iter::of(c, &a.value(0))?;
    while let Some(identity) = crate::with_iter_host(c.host, || c.host.next_item(&identities))? {
        let equivalents = super::random_reduce102::equivalents(c, &identity)?;
        if membership(c, &equivalents, &a.value(1))? {
            return Ok(Value::Bool(true));
        }
    }
    Ok(Value::Bool(false))
}
pub static IS_DEGENERATE: Op = Op::function(
    "is_degenerate",
    "sympy.physics.quantum.identitysearch.is_degenerate",
    &[pos("identity_set", Ty::Any), pos("gate_identity", Ty::Any)],
    Ty::Any,
    is_degenerate,
)
.borrow_objects();
crate::register_ops! { IS_DEGENERATE }
