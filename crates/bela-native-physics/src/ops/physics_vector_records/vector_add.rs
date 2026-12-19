//! Shared Vector addition with explicit entry-point callback contracts.
use super::{dyadic_state, vector_native};
use crate::object::{attr, base};
use crate::{Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;

pub enum Entry {
    Installed,
    SourceFrame,
}

pub fn add(
    c: &Ctx<'_>,
    this: &Value,
    other: &Value,
    left: Option<Value>,
    entry: Entry,
) -> Result<Value> {
    let mut other = other.clone();
    let installed = matches!(entry, Entry::Installed);
    let zero = if installed {
        crate::ops::physics_vector_owner108::is_zero(c, &other)?
    } else {
        dyadic_state::eq_zero(c, &other)?
    };
    if zero {
        return Ok(this.clone());
    }
    if installed {
        let checker = base::global_value(
            c,
            "sympy.physics.vector.vector",
            "_check_vector",
            Value::Builtin("_physics_check_vector108"),
        )?;
        if !matches!(checker, Value::Builtin("_physics_check_vector108")) {
            other = base::construct(c, &checker, vec![other], vec![])?;
        } else if !c
            .host
            .instance_of(&other, &crate::ops::physics_vector_owner108::class(c)?)?
        {
            return Err(Error::Type(format!("Expected an instance of <class 'sympy.physics.vector.vector.Vector'>, but received object '{}' of {}.", c.host.format_object(&other)?, c.host.type_name(&other))).into());
        }
    } else {
        super::check_vector(c, &other)?;
        if let Some(result) = vector_native::add(c, this, &other)? {
            return Ok(result);
        }
    }
    let class = if installed {
        crate::ops::physics_vector_owner108::class(c)?
    } else {
        match c
            .host
            .native_class_object(&crate::ops::physics_vector_owner108::CLASS)?
        {
            Some(class) => class,
            None => Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
        }
    };
    let left = match left {
        Some(value) => value,
        None => attr::get(c, this, "args")?,
    };
    let right = attr::get(c, &other, "args")?;
    let args = raw_ops::binary(c, Arith::Add, &left, &right)?;
    base::construct(c, &class, vec![args], vec![])
}
