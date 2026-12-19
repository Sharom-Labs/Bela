//! The singleton-style registry base: writes target the receiver's class.
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

crate::register_ops! { REGISTRY_SETATTR, REGISTRY_DELATTR, }
crate::register_classes! { REGISTRY, }
crate::register_shapes! { REGISTRY_SHAPE, }

pub static REGISTRY: ClassSpec = ClassSpec {
    key: "sympy.core.core.Registry",
    name: "Registry",
    module: "sympy.core.core",
    properties: &[],
    methods: &[&REGISTRY_SETATTR, &REGISTRY_DELATTR],
};
pub static REGISTRY_SHAPE: Shape = Shape {
    class: &REGISTRY,
    mro: &[],
    layout: Layout::Slots {
        names: &[],
        dict: false,
    },
};

pub static REGISTRY_SETATTR: Op = Op::method(
    "Registry.__setattr__",
    "sympy.core.core.Registry.__setattr__",
    "Registry",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("obj", Ty::Any),
    ],
    Ty::Any,
    set,
)
.borrow_objects();
pub static REGISTRY_DELATTR: Op = Op::method(
    "Registry.__delattr__",
    "sympy.core.core.Registry.__delattr__",
    "Registry",
    &[pos("self", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    delete,
)
.borrow_objects();

pub fn name(c: &Ctx<'_>, value: &Value) -> Result<String> {
    if let Value::Str(name) = value {
        return Ok(name.to_string());
    }
    c.host.str_arg(value).ok_or_else(|| {
        Error::Type(format!(
            "attribute name must be string, not '{}'",
            c.host.type_name(value)
        ))
        .into()
    })
}

pub fn set(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, REGISTRY.module, "setattr", Value::Builtin("setattr"))?;
    let class = attr::get(c, &a.value(0), "__class__")?;
    if matches!(function, Value::Builtin("setattr")) {
        let name = name(c, &a.value(1))?;
        if let Some(target) = native_target(c, &class) {
            base::class_set(c, target, &name, a.value(2))?;
        } else {
            attr::set(c, &class, &name, a.value(2))?;
        }
        Ok(Value::None)
    } else {
        c.host
            .call_object(&function, vec![class, a.value(1), a.value(2)])?;
        Ok(Value::None)
    }
}

pub fn delete(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, REGISTRY.module, "delattr", Value::Builtin("delattr"))?;
    let class = attr::get(c, &a.value(0), "__class__")?;
    if matches!(function, Value::Builtin("delattr")) {
        let name = name(c, &a.value(1))?;
        if let Some(target) = native_target(c, &class) {
            base::class_del(c, target, &name)?;
        } else {
            attr::del(c, &class, &name)?;
        }
        Ok(Value::None)
    } else {
        c.host.call_object(&function, vec![class, a.value(1)])?;
        Ok(Value::None)
    }
}

// A dynamic class expression (self.__class__), not the defining Registry
// class. Use identities, never the caller's mutable spelling, to select the
// namespace supported by the general class-state bridge.
pub fn native_target(c: &Ctx<'_>, class: &Value) -> Option<base::Base> {
    crate::object::class::all()
        .find(|spec| {
            c.host
                .same_object(class, &Value::ClassIdentity(spec.identity()))
        })
        .map(base::Base::Native)
}
