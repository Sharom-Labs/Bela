//! Data-only access to engine parent graphs, shared by both runtimes.
use super::parents::{self, Parent, State};
use crate::object::{attr, instance};
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Ty, pos},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

// Source parents retain their actual generic engine record. These transport
// operations must not try to decode that record as the retired typed carrier.
fn source(c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
    let shared = match value {
        Value::Shared(shared) => Some(shared.clone()),
        _ => c.host.shared_object(value)?,
    };
    let Some(shared) = shared else {
        return Ok(None);
    };
    let value = Value::Shared(shared);
    let Some(state) = instance::of(&value) else {
        return Ok(None);
    };
    if matches!(
        instance::spec(&state)?.key,
        "sympy.polys.rings.PolyRing" | "sympy.polys.fields.FracField"
    ) {
        Ok(Some(value))
    } else {
        Ok(None)
    }
}
fn state(c: &Ctx<'_>, v: &Value) -> Result<State> {
    let shared = c
        .host
        .shared_object(v)?
        .ok_or_else(|| Error::Type("expected a polynomial parent".into()))?;
    shared
        .typed::<Parent>()
        .ok_or_else(|| Error::Type("expected a polynomial parent".into()).into())
}
pub static GET: Op = Op::function(
    "_poly_parent_get",
    "sympy_bela._runtime.poly_parent_get",
    &[pos("parent", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    |c, a| {
        let name = c.host.to_str(&a.value(1))?;
        if let Some(parent) = source(c, &a.value(0))? {
            return attr::get(c, &parent, &name);
        }
        parents::attribute(c, &state(c, &a.value(0))?, &name)
    },
)
.borrow_objects();
pub static SET: Op = Op::function(
    "_poly_parent_set",
    "sympy_bela._runtime.poly_parent_set",
    &[
        pos("parent", Ty::Any),
        pos("name", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let name = c.host.to_str(&a.value(1))?;
        if let Some(parent) = source(c, &a.value(0))? {
            attr::set(c, &parent, &name, a.value(2))?;
        } else {
            parents::set_attribute(&state(c, &a.value(0))?, name, a.value(2))?;
        }
        Ok(Value::None)
    },
)
.borrow_objects();
pub static SAME: Op = Op::function(
    "_poly_parent_same",
    "sympy_bela._runtime.poly_parent_same",
    &[pos("left", Ty::Any), pos("right", Ty::Any)],
    Ty::Any,
    |c, a| {
        let left = source(c, &a.value(0))?;
        let right = source(c, &a.value(1))?;
        if left.is_some() || right.is_some() {
            return Ok(Value::Bool(match (left, right) {
                (Some(left), Some(right)) => c.host.same_object(&left, &right),
                _ => false,
            }));
        }
        Ok(Value::Bool(
            state(c, &a.value(0))?
                .object()
                .is(&state(c, &a.value(1))?.object()),
        ))
    },
)
.borrow_objects();
pub static OF: Op = Op::function(
    "_poly_parent_of",
    "sympy_bela._runtime.poly_parent_of",
    &[pos("element", Ty::Any)],
    Ty::Any,
    |c, a| {
        let v = a.value(0);
        let shared = match &v {
            Value::Shared(object) => Some(object.clone()),
            _ => c.host.shared_object(&v)?,
        };
        if let Some(shared) = shared {
            let value = Value::Shared(shared);
            if let Some(state) = instance::of(&value) {
                let name = match instance::spec(&state)?.key {
                    "sympy.polys.rings.PolyElement" => Some("ring"),
                    "sympy.polys.fields.FracElement" => Some("field"),
                    _ => None,
                };
                if let Some(name) = name {
                    return attr::get(c, &value, name);
                }
            }
        }
        if let Some(e) = crate::models::transport::elem(&(&v)) {
            if let Some(parent) = &e.parent {
                return Ok(Value::Shared(parent.clone()));
            }
        }
        let domain = if let Some(e) = crate::models::transport::elem(&(&v)) {
            Some(e.dom.clone())
        } else {
            c.host.domain_element(&v)?.map(|(d, _)| d)
        };
        match domain {
            Some(bela_polys::domain::Dom::Poly(r)) => Ok(parents::value(r, false)),
            Some(bela_polys::domain::Dom::Frac(r)) => Ok(parents::value(r, true)),
            _ => Err(Error::Type("expected a polynomial or fraction element".into()).into()),
        }
    },
)
.borrow_objects();
fn fork(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some(parent) = source(c, &a.value(0))? {
        let state = instance::of(&parent).unwrap();
        let spec = instance::spec(&state)?;
        let (class, fields) = match instance::split(&state)? {
            instance::Split::Native(class, _, fields) => (class, fields),
            instance::Split::Hosted(view) => {
                let fields = view.get_attr("__dict__")?;
                let fields = crate::object::dict::of(&fields)
                    .ok_or_else(|| Error::Type("expected the parent instance dictionary".into()))?;
                (view.class()?, fields)
            }
        };
        let copy = instance::new(spec, class);
        let fields_copy = crate::object::dict::new(crate::object::dict::Flavor::Dict);
        for (key, value) in crate::object::dict::items(c, &fields)? {
            crate::object::dict::set_item(c, &fields_copy, key, value)?;
        }
        instance::set_dict(&copy, fields_copy)?;
        return Ok(Value::Shared(copy.object()));
    }
    Ok(Value::Shared(
        parents::fork(&state(c, &a.value(0))?)?.object(),
    ))
}
/// Independent engine data allocation, not Python's copy/pickle protocol.
pub static FORK: Op = Op::function(
    "_poly_parent_fork",
    "sympy_bela._runtime.poly_parent_fork",
    &[pos("parent", Ty::Any)],
    Ty::Any,
    fork,
)
.borrow_objects();

/// PRIVATE_FUNCTIONS: ordinary optional field lookup on the existing parent
/// store. Preserve the real field and propagate every non-missing exception.
pub fn optional_field(c: &Ctx<'_>, object: Value, name: &str) -> Result<Option<Value>> {
    let result = crate::method_dispatch::invoke(c, &GET, object, vec![Value::str(name)]);
    match result {
        Ok(value) => super::sparse_element_general14::source_owner(c, value).map(Some),
        Err(crate::NativeError::Core(Error::Attribute(_))) => Ok(None),
        Err(error) => Err(error),
    }
}
