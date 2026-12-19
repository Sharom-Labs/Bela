//! Shared-table operations of `sympy.polys.polyutils` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, base, dict, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `__getstate__(self, cls=None)`
pub static PICKLABLEWITHSLOTS_GETSTATE: Op = Op::method(
    "PicklableWithSlots.__getstate__",
    "sympy.polys.polyutils.PicklableWithSlots.__getstate__",
    "PicklableWithSlots",
    &[pos("self", Ty::Any), opt("cls", Ty::Any, Lit::None)],
    Ty::Any,
    picklablewithslots_getstate,
)
.borrow_objects();

fn picklablewithslots_getstate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let cls = if a.value(1).is_none() || c.host.same_object(&a.value(1), &Value::None) {
        base::type_of(c, &this)?
    } else {
        a.value(1)
    };
    let result = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let bases = attr::get(c, &cls, "__bases__")?;
    let object_state = if c.host.exports_containers() {
        let object = base::global_value(c, "builtins", "object", Value::None)?;
        c.host.optional_attribute(&object, "__getstate__")?
    } else {
        None
    };
    for base in iter::items(c, &bases)? {
        let state = match attr::get(c, &base, "__getstate__") {
            Ok(v) => Some(v),
            Err(e) if matches!(crate::exception_class(&e), Some("AttributeError")) => None,
            Err(e) => return Err(e),
        };
        if let Some(state) = state
            && !object_state
                .as_ref()
                .is_some_and(|s| c.host.same_object(s, &state))
        {
            let inherited = c.host.call_object(&state, vec![this.clone(), base])?;
            attr::call(c, &result, "update", vec![inherited])?;
        }
    }
    for key in iter::items(c, &attr::get(c, &cls, "__slots__")?)? {
        let name = c.host.to_str(&key)?;
        match attr::get(c, &this, &name) {
            Ok(value) => slot::set_item(c, &result, key, value)?,
            Err(e) if matches!(crate::exception_class(&e), Some("AttributeError")) => (),
            Err(e) => return Err(e),
        }
    }
    Ok(result)
}

/// `__setstate__(self, d)`
pub static PICKLABLEWITHSLOTS_SETSTATE: Op = Op::method(
    "PicklableWithSlots.__setstate__",
    "sympy.polys.polyutils.PicklableWithSlots.__setstate__",
    "PicklableWithSlots",
    &[pos("self", Ty::Any), pos("d", Ty::Any)],
    Ty::Any,
    picklablewithslots_setstate,
)
.borrow_objects();

fn picklablewithslots_setstate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mapping = attr::call(c, &a.value(1), "items", vec![])?;
    for pair in iter::items(c, &mapping)? {
        let pair = iter::items(c, &pair)?;
        attr::set(c, &a.value(0), &c.host.to_str(&pair[0])?, pair[1].clone())?;
    }
    Ok(Value::None)
}

crate::register_ops! {
    PICKLABLEWITHSLOTS_GETSTATE,
    PICKLABLEWITHSLOTS_SETSTATE,
}

crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.polyutils.PicklableWithSlots",
    name: "PicklableWithSlots",
    module: "sympy.polys.polyutils",
    properties: &[],
    methods: &[&PICKLABLEWITHSLOTS_GETSTATE, &PICKLABLEWITHSLOTS_SETSTATE],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::Slots {
        names: &[],
        dict: false,
    },
};
