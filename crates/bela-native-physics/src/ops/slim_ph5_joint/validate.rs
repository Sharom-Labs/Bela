//! Coordinate validation shared with equation-method consumers.
use super::*;
use crate::object::set::{self, Flavor};
fn coords(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if none(c, value) {
        Ok(native_list(vec![]))
    } else if !c.host.iterable(value)? {
        Ok(native_list(vec![value.clone()]))
    } else {
        Ok(value.clone())
    }
}
fn collected_set(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let iterator = c.host.iterator(value)?;
    let mut values = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? {
        values.push(value);
    }
    Ok(Value::Shared(
        set::from_iterable(c, Flavor::Set, &Value::List(values))?.object(),
    ))
}
pub fn validate(
    c: &Ctx<'_>,
    coordinates: &Value,
    speeds: &Value,
    duplicate: &Value,
    dynamic: &Value,
    auxiliary: &Value,
) -> Result<Value> {
    let time = time(c)?;
    let time_set =
        Value::Shared(set::from_iterable(c, Flavor::Set, &Value::Tuple(vec![time]))?.object());
    let coordinates = coords(c, coordinates)?;
    let speeds = coords(c, speeds)?;
    let auxiliary = coords(c, auxiliary)?;
    let mut messages = Vec::new();
    if c.host.truthy(duplicate)? {
        let mut duplicates = Vec::new();
        for values in [&coordinates, &speeds, &auxiliary] {
            let seen = set::new(c, Flavor::Set)?;
            let duplicate = set::new(c, Flavor::Set)?;
            let iterator = c.host.iterator(values)?;
            while let Some(value) = c.host.next_object(&iterator)? {
                let target = if set::contains(c, &seen, &value)? {
                    &duplicate
                } else {
                    &seen
                };
                attr::call(c, &Value::Shared(target.object()), "add", vec![value])?;
            }
            duplicates.push(duplicate);
        }
        let overlap = attr::call(
            c,
            &collected_set(c, &coordinates)?,
            "intersection",
            vec![speeds.clone()],
        )?;
        let union = attr::call(
            c,
            &collected_set(c, &coordinates)?,
            "union",
            vec![speeds.clone()],
        )?;
        let auxiliary_overlap = attr::call(c, &union, "intersection", vec![auxiliary.clone()])?;
        for (index, label) in [
            (0, "generalized coordinates"),
            (1, "generalized speeds"),
            (2, "auxiliary speeds"),
        ] {
            if set::len(c, &duplicates[index])? != 0 {
                let text = c.host.to_str(&Value::Shared(duplicates[index].object()))?;
                messages.push(format!(
                    "The {label} {text} are duplicated, all {label} should be unique."
                ));
            }
        }
        if c.host.truthy(&overlap)? {
            messages.push(format!(
                "{} are defined as both generalized coordinates and generalized speeds.",
                c.host.to_str(&overlap)?
            ));
        }
        if c.host.truthy(&auxiliary_overlap)? {
            messages.push(format!("The auxiliary speeds {} are also defined as generalized coordinates or generalized speeds.",c.host.to_str(&auxiliary_overlap)?));
        }
    }
    if c.host.truthy(dynamic)? {
        let applied = base::global_value(
            c,
            "sympy.core.function",
            "AppliedUndef",
            Value::Class("sympy.core.function.AppliedUndef".into()),
        )?;
        let derivative = base::global_value(
            c,
            "sympy.core.function",
            "Derivative",
            Value::Class("sympy.core.function.Derivative".into()),
        )?;
        for (values, label) in [
            (&coordinates, "Generalized coordinate"),
            (&speeds, "Generalized speed"),
            (&auxiliary, "Auxiliary speed"),
        ] {
            let iterator = c.host.iterator(values)?;
            while let Some(value) = c.host.next_object(&iterator)? {
                if !((c.host.instance_of(&value, &applied)?
                    || c.host.instance_of(&value, &derivative)?)
                    && raw_ops::equal_objects(
                        c,
                        &attr::get(c, &value, "free_symbols")?,
                        &time_set,
                    )?)
                {
                    messages.push(format!(
                        "{label} \"{}\" is not a dynamicsymbol.",
                        c.host.to_str(&value)?
                    ));
                }
            }
        }
    }
    if messages.is_empty() {
        Ok(Value::None)
    } else {
        Err(Error::InvalidArgument(messages.join("\n")).into())
    }
}
