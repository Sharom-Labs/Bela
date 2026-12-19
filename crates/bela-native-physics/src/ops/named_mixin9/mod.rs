//! Biomechanics' property-only naming mixin on the general object model.
use crate::object::class::{ClassSpec, Property};
use crate::object::{attr, base, instance};
use crate::{Ctx, Result, Value};
use bela_core::Error;

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.biomechanics._mixin._NamedMixin",
    name: "_NamedMixin",
    module: "sympy.physics.biomechanics._mixin",
    properties: &[Property {
        name: "name",
        get: name,
        set: Some(set_name),
    }],
    methods: &[],
};
crate::register_classes! { CLASS, }

pub fn builtin(c: &Ctx<'_>, name: &str) -> Result<Value> {
    c.host
        .module_value("builtins", name, Value::Class(name.into()))
}

/// The source uses `type(v)`, not the potentially replaced `v.__class__`.
pub fn actual_type(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    base::call_global(c, "builtins", "type", vec![v.clone()], vec![], |c, args| {
        if instance::of(&args[0]).is_some() {
            base::type_of(c, &args[0])
        } else {
            Ok(Value::Class(c.host.type_name(&args[0]).into()))
        }
    })
}

pub fn name(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    attr::get(c, this, "_name")
}

pub fn set_name(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    if attr::has(c, this, "_name")? {
        let message = format!(
            "Can't set attribute `name` to {} as it is immutable.",
            c.host.repr(&value)?
        );
        return Err(Error::Attribute(message).into());
    }
    let str_class = builtin(c, "str")?;
    let is_str = if c.host.exports_containers() {
        c.host.instance_of(&value, &str_class)?
    } else {
        matches!(&value, Value::Str(_))
    };
    if !is_str {
        // Preserve f-string evaluation order: repr(name), type(name), str.
        let label = c.host.repr(&value)?;
        let kind = actual_type(c, &value)?;
        let kind = c.host.format_object(&kind)?;
        let expected = c.host.format_object(&str_class)?;
        return Err(Error::Type(format!(
            "Name {label} passed to `name` was of type {kind}, must be {expected}."
        ))
        .into());
    }
    // Source set membership, including the hash/eq hooks of str subclasses.
    let empty =
        crate::object::set::from_items(c, crate::object::set::Flavor::Set, vec![Value::str("")])?;
    if crate::object::set::contains(c, &empty, &value)? {
        let label = c.host.repr(&value)?;
        let kind = actual_type(c, &str_class)?;
        let kind = c.host.format_object(&kind)?;
        return Err(Error::InvalidArgument(format!(
            "Name {label} is invalid, must be a nonzero length {kind}."
        ))
        .into());
    }
    attr::set(c, this, "_name", value)
}
