//! Euler sequence validation and construction through live axis constructors.

use super::quaternion_wrappers11::{call, global};
use crate::object::{attr, base, iter, list, set, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

pub static QUATERNION_FROM_EULER: Op = Op::method(
    "Quaternion.from_euler",
    "sympy.algebras.quaternion.Quaternion.from_euler",
    "Quaternion",
    &[
        pos("cls", Ty::Any),
        pos("angles", Ty::Any),
        pos("seq", Ty::Any),
    ],
    Ty::Any,
    from_euler,
)
.classmethod()
.borrow_objects();
pub static IS_EXTRINSIC: Op = Op::function(
    "_is_extrinsic",
    "sympy.algebras.quaternion._is_extrinsic",
    &[pos("seq", Ty::Any)],
    Ty::Any,
    is_extrinsic,
)
.borrow_objects();

pub fn unpack(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let iterator = iter::of(c, value)?;
    let mut result = Vec::new();
    for _ in 0..3 {
        match c.host.next_object(&iterator)? {
            Some(value) => result.push(value),
            None => {
                return Err(Error::InvalidArgument(format!(
                    "not enough values to unpack (expected 3, got {})",
                    result.len()
                ))
                .into());
            }
        }
    }
    if c.host.next_object(&iterator)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 3)".into()).into());
    }
    Ok(result)
}
pub fn lower(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Value::Str(text) = value {
        return Ok(Value::str(&super::quaternion_euler_unicode::lowercase(
            text,
        )));
    }
    attr::call(c, value, "lower", vec![])
}
pub fn is_extrinsic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let seq = a.value(0);
    let wrong_type = if c.host.exports_containers() {
        let actual_type = c.host.class_of(&seq)?;
        let string_type = global(c, "str", Value::Builtin("str"))?;
        c.truthy(&c.host.rich_compare("!=", &actual_type, &string_type)?)?
    } else {
        !matches!(seq, Value::Str(_))
    };
    if wrong_type {
        return Err(Error::InvalidArgument("Expected seq to be a string.".into()).into());
    }
    if slot::len(c, &seq)? != 3 {
        let text = c.host.to_str(&seq)?;
        return Err(Error::InvalidArgument(format!("Expected 3 axes, got `{text}`.")).into());
    }
    let (intrinsic, extrinsic) = if c.host.exports_containers() {
        let intrinsic = attr::call(c, &seq, "isupper", vec![])?;
        let extrinsic = attr::call(c, &seq, "islower", vec![])?;
        (intrinsic, extrinsic)
    } else {
        let text = c.host.to_str(&seq)?;
        let (upper, lower) = super::quaternion_euler_unicode::flags(&text);
        (Value::Bool(upper), Value::Bool(lower))
    };
    if !c.truthy(&intrinsic)? && !c.truthy(&extrinsic)? {
        return Err(Error::InvalidArgument("seq must either be fully uppercase (for extrinsic rotations), or fully lowercase, for intrinsic rotations).".into()).into());
    }
    let axes = unpack(c, &lower(c, &seq)?)?;
    if c.truthy(&c.host.rich_compare("==", &axes[0], &axes[1])?)?
        || c.truthy(&c.host.rich_compare("==", &axes[1], &axes[2])?)?
    {
        return Err(Error::InvalidArgument("Consecutive axes must be different".into()).into());
    }
    let letters = iter::items(c, &seq)?;
    let allowed = "xyzXYZ"
        .chars()
        .map(|ch| Value::str(&ch.to_string()))
        .collect::<Vec<_>>();
    let letters = Value::Shared(set::from_items(c, set::Flavor::Set, letters)?.object());
    let allowed = Value::Shared(set::from_items(c, set::Flavor::Set, allowed)?.object());
    let bad = attr::call(c, &letters, "difference", vec![allowed])?;
    if c.truthy(&bad)? {
        let mut spelling = String::new();
        for letter in iter::items(c, &bad)? {
            spelling.push_str(&c.host.to_str(&letter)?);
        }
        return Err(Error::InvalidArgument(format!(
            "Expected axes from `seq` to be from ['x', 'y', 'z'] or ['X', 'Y', 'Z'], got {spelling}"
        ))
        .into());
    }
    Ok(extrinsic)
}
pub fn item(c: &Ctx<'_>, value: &Value, index: usize) -> Result<Value> {
    let index = Value::int_u64(index as u64);
    if matches!(value, Value::List(_) | Value::Tuple(_)) {
        return crate::indexed::item(c, value, &index);
    }
    slot::get_item(c, value, &index)
}
pub fn from_euler(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let angles = a.value(1);
    if slot::len(c, &angles)? != 3 {
        return Err(Error::InvalidArgument("3 angles must be given.".into()).into());
    }
    let extrinsic = base::call_global(
        c,
        "sympy.algebras.quaternion",
        "_is_extrinsic",
        vec![a.value(2)],
        vec![],
        |c, values| c.host.call_operation(c, &IS_EXTRINSIC, values),
    )?;
    let axes = unpack(c, &lower(c, &a.value(2))?)?;
    let mut basis = Vec::new();
    for axis in axes {
        let mut values = Vec::new();
        for character in ["x", "y", "z"] {
            values.push(Value::int(
                if c.truthy(&c.host.rich_compare("==", &Value::str(character), &axis)?)? {
                    1
                } else {
                    0
                },
            ));
        }
        basis.push(Value::Shared(list::new(values).object()));
    }
    let mut rotations = Vec::new();
    for (index, axis) in basis.into_iter().enumerate() {
        let function = attr::get(c, &a.value(0), "from_axis_angle")?;
        let angle = item(c, &angles, index)?;
        rotations.push(base::construct(c, &function, vec![axis, angle], vec![])?);
    }
    if c.truthy(&extrinsic)? {
        rotations.reverse();
    }
    let simplify = global(c, "trigsimp", Value::Builtin("trigsimp"))?;
    let first = super::quaternion_mul::multiply(c, rotations[0].clone(), rotations[1].clone())?;
    let result = super::quaternion_mul::multiply(c, first, rotations[2].clone())?;
    if !c.host.exports_containers()
        && matches!(simplify, Value::Builtin("trigsimp"))
        && crate::object::instance::of(&result).is_some()
        && c.host.instance_of(
            &result,
            &Value::ClassIdentity(super::quaternion_object::QUATERNION.identity()),
        )?
    {
        let constructor = base::type_of(c, &result)?;
        let original = c.basic(&result)?;
        let simplified = call(c, &simplify, vec![result.clone()])?;
        let simplified = c.basic(&simplified)?;
        if simplified == original {
            return Ok(result);
        }
        let arguments = simplified.args().iter().cloned().map(Value::Expr).collect();
        return base::construct(c, &constructor, arguments, vec![]);
    }
    call(c, &simplify, vec![result])
}

crate::register_ops! { QUATERNION_FROM_EULER, IS_EXTRINSIC, }
