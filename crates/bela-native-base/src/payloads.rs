//! Protocol tables of the payloads that predate the object model
//! (milestone D, consolidation). Each table answers exactly what that
//! payload's per-type arms in the hub files answered (`Value::py_repr`,
//! `Value::to_expr`, `Host::sequence_len`/`iterator`, the Python view), so
//! those arms are deleted (contract A1's deletion rule; golden tests in
//! `tests_payloads`).
//!
//! The tables attach by *payload type*: [`by_type`] maps a payload's type
//! to its table, consulted by `SharedObject::protocols` for objects made
//! with `Shared::new`. So no constructor changes, and each family's own
//! module (edited by the lanes) is untouched.
use std::any::{Any, TypeId};

use crate::Value;
use crate::protocols::{Protocols, SHARED_KIND};
use crate::shared::SharedObject;

pub fn value(o: &SharedObject) -> Value {
    Value::Shared(o.clone())
}

/// `shared_map::Mapping`: length and key iteration (its repr stays the
/// generic `<shared Mapping>`).
pub static MAPPING: Protocols = Protocols {
    name: "shared_map",
    c_kind: SHARED_KIND,
    len: Some(|o, _| {
        let state = o.typed::<crate::shared_map::Mapping>().expect("a mapping");
        Ok(crate::shared_map::iteration(&state)?.1)
    }),
    iter: Some(|o, _| mapping_cursor(o, crate::container_protocol::Projection::Keys)),
    mapping_iter: Some(|o, _, projection| mapping_cursor(o, projection)),
    ..Protocols::EMPTY
};

/// A shared map's live cursor: entries read at each step by the host
/// (runtime-held keys stay the runtime's), exhaustion sticky.
pub fn mapping_cursor(
    o: &SharedObject,
    projection: crate::container_protocol::Projection,
) -> crate::Result<Value> {
    let state = o.typed::<crate::shared_map::Mapping>().expect("a mapping");
    let version = crate::shared_map::iteration(&state)?;
    let mut index = 0;
    let mut done = false;
    Ok(Value::iter(move || {
        if done {
            return Ok(None);
        }
        let Some((key, value)) =
            crate::iter_ctx(|c| c.host.mapping_iteration_entry(&state, version, index))?
        else {
            done = true;
            return Ok(None);
        };
        index += 1;
        Ok(Some(crate::container_protocol::project(
            projection, key, value,
        )))
    }))
}

// prep-N5: compatibility aliases for existing adapter/test callers.
pub use crate::owned_data::{iter as physics_iter, mapping_iter as physics_mapping_iter};

/// `record::Record`: a node-carrying kind prints and projects as its node.
pub static RECORD: Protocols = Protocols {
    name: "record",
    c_kind: SHARED_KIND,
    repr: Some(|o, _| {
        if crate::record::has_node(o.kind()) {
            let state = o.typed::<crate::record::Record>().expect("a record");
            return crate::record::get(&state, "_node")?.py_repr();
        }
        Ok(format!("<shared {}>", o.kind()))
    }),
    to_expr: Some(|o, _| {
        if !crate::record::has_node(o.kind()) {
            return Ok(None);
        }
        let state = o.typed::<crate::record::Record>().expect("a record");
        Ok(match crate::record::get(&state, "_node").ok() {
            Some(Value::Expr(node)) => Some(node),
            _ => None,
        })
    }),
    get_attr: Some(|o, c, name| record_attr(o, c, name).map(Some)),
    call_method: Some(record_call),
    ..Protocols::EMPTY
};

/// `record.method(*args)`: a member stored on the record is called; a
/// method declared along the kind's native MRO (a Cartan type's
/// `rank`/`series`, `Standard_Cartan`'s) is that class's table entry.
pub fn record_call(
    o: &SharedObject,
    c: &crate::Ctx<'_>,
    method: &str,
    args: Vec<Value>,
) -> crate::Result<Option<Value>> {
    let state = o.typed::<crate::record::Record>().expect("a record");
    let member = {
        let guard = state
            .lock()
            .map_err(|_| bela_core::Error::Runtime("record poisoned".into()))?;
        guard
            .fields
            .iter()
            .find(|(name, _)| name == method)
            .map(|(_, value)| value.clone())
    };
    if let Some(function) = member {
        return c.host.call_object(&function, args).map(Some);
    }
    if let Some(owner) = crate::record::method_owner(o.kind(), method) {
        let name = format!("{owner}.{method}");
        let operation = crate::method_dispatch::operation(&name).ok_or_else(|| {
            bela_core::Error::Unsupported(format!("unported native default {name}"))
        })?;
        return crate::method_dispatch::invoke(c, operation, value(o), args).map(Some);
    }
    if let Some(delegate) = crate::record::kind(o.kind()).and_then(|kind| kind.delegate.as_ref())
        && !delegate.own.contains(&method)
    {
        let receiver = crate::record::get(&state, delegate.to)?;
        // A retained field of an unrelated type does not extend this kind's
        // method surface (e.g. a Symbol's series is not TFM.series). Native
        // missing methods retain the declared-kind Unsupported contract.
        if !c.host.exports_containers()
            && (c.host.type_name(&receiver) != o.kind()
                || !crate::object::attr::has(c, &receiver, method)?)
        {
            return Ok(None);
        }
        return crate::object::attr::call(c, &receiver, method, args).map(Some);
    }
    Ok(None)
}

/// A record's attributes: its class's declared properties (the control
/// systems' derived ones), its delegate's attributes, else its fields.
pub fn record_attr(o: &SharedObject, c: &crate::Ctx<'_>, name: &str) -> crate::Result<Value> {
    let state = o.typed::<crate::record::Record>().expect("a record");
    let kind = crate::record::kind(o.kind()).expect("a declared record kind");
    if let Some(property) = kind.class.property(name) {
        return (property.get)(c, &value(o));
    }
    if let Some(delegate) = &kind.delegate
        && !delegate.own.contains(&name)
    {
        return c
            .host
            .get_attr(&crate::record::get(&state, delegate.to)?, name);
    }
    crate::record::get(&state, name)
}

/// `monomial_objects::Object` (Monomial).

/// `element_state::Owner`: a polynomial ring or field element.

/// `parents::Parent`: a polynomial ring or fraction field.

pub fn by_type(state: &(dyn Any + Send + Sync)) -> Option<&'static Protocols> {
    use std::sync::Mutex;
    let id = state.type_id();
    let table: &[(TypeId, &'static Protocols)] = &[
        (TypeId::of::<Mutex<crate::shared_map::Mapping>>(), &MAPPING),
        (TypeId::of::<Mutex<crate::record::Record>>(), &RECORD),
    ];
    table
        .iter()
        .find(|(t, _)| *t == id)
        .map(|(_, p)| *p)
        .or_else(|| crate::registry::shared_protocols(state))
}
