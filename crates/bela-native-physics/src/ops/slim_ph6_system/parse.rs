//! Object/coordinate/expression validation and immutable column construction.
use super::*;
use crate::object::set;
pub(super) fn objects(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if !iterable(c, v)? {
        return Ok(source_list(c, vec![v.clone()])?);
    }
    root_builtin(c, "list", vec![slice(c, v)?])
}
pub(super) fn check(
    c: &Ctx<'_>,
    objects: &Value,
    old: &Value,
    expected: &Value,
    name: &str,
    type_name: &str,
) -> Result<Value> {
    let seen = set::from_items(c, set::Flavor::Set, crate::context::readers::list(c, old)?)?;
    let duplicates = set::new(c, set::Flavor::Set)?;
    let wrong = set::new(c, set::Flavor::Set)?;
    let it = c.host.iterator(objects)?;
    while let Some(obj) = c.host.next_object(&it)? {
        if !c.host.instance_of(&obj, expected)? {
            set::add(c, &wrong, obj.clone())?;
        }
        if set::contains(c, &seen, &obj)? {
            set::add(c, &duplicates, obj)?;
        } else {
            set::add(c, &seen, obj)?;
        }
    }
    if set::len(c, &wrong)? != 0 {
        return Err(Error::Type(format!(
            "{name} {} are not {type_name}.",
            c.host.to_str(&Value::Shared(wrong.object()))?
        ))
        .into());
    }
    if set::len(c, &duplicates)? != 0 {
        return Err(Error::InvalidArgument(format!(
            "{name} {} have already been added to the system.",
            c.host.to_str(&Value::Shared(duplicates.object()))?
        ))
        .into());
    }
    Ok(Value::None)
}
pub(super) fn coordinates(
    c: &Ctx<'_>,
    t: &Value,
    new: &Value,
    ind: &Value,
    old_ind: &Value,
    old_dep: &Value,
    kind: &str,
) -> Result<Value> {
    let ci = slice(c, old_ind)?;
    let cd = slice(c, old_dep)?;
    let ind = if !iterable(c, ind)? {
        source_list(c, vec![ind.clone(); slot::len(c, new)?])?
    } else {
        ind.clone()
    };
    let coords = c.host.iterator(new)?;
    let independent = c.host.iterator(&ind)?;
    while let Some(coord) = c.host.next_object(&coords)? {
        let Some(indep) = c.host.next_object(&independent)? else {
            break;
        };
        let target = if c.truthy(&indep)? { &ci } else { &cd };
        attr::call(c, target, "append", vec![coord])?;
    }
    let mut current: Vec<(String, Value)> = vec![];
    for (name, a, b) in [
        ("coordinates", "q_ind", "q_dep"),
        ("speeds", "u_ind", "u_dep"),
    ] {
        let combined = binary(
            c,
            Arith::Add,
            &slice(c, &attr::get(c, t, a)?)?,
            &slice(c, &attr::get(c, t, b)?)?,
        )?;
        current.push((name.into(), combined));
    }
    current.push(("u_auxiliary".into(), slice(c, &attr::get(c, t, "_u_aux")?)?));
    let combined = binary(c, Arith::Add, &ci, &cd)?;
    if let Some((_, value)) = current.iter_mut().find(|(key, _)| key == kind) {
        *value = combined;
    } else {
        current.push((kind.into(), combined));
    }
    let validate = function_value(c, "_validate_coordinates")?;
    base::construct(c, &validate, vec![], current)?;
    Ok(Value::Tuple(vec![immutable(c, &ci)?, immutable(c, &cd)?]))
}
pub(super) fn expressions(
    c: &Ctx<'_>,
    new: &Value,
    old: &Value,
    name: &str,
    negatives: &Value,
) -> Result<Value> {
    let old = slice(c, old)?;
    let new = root_builtin(c, "list", vec![new.clone()])?;
    let check = if c.truthy(negatives)? {
        let neg = source_list(c, vec![])?;
        let it = c.host.iterator(&old)?;
        while let Some(e) = c.host.next_object(&it)? {
            attr::call(c, &neg, "append", vec![negative(c, &e)?])?;
        }
        binary(c, Arith::Add, &old, &neg)?
    } else {
        old.clone()
    };
    let system = class(c, "System")?;
    attr::call(
        c,
        &system,
        "_check_objects",
        vec![
            new.clone(),
            check,
            base::global_value(c, "sympy", "Basic", Value::Class("Basic".into()))?,
            Value::str(name),
            Value::str("expressions"),
        ],
    )?;
    let it = c.host.iterator(&new)?;
    while let Some(expr) = c.host.next_object(&it)? {
        if raw_ops::equal_objects(c, &expr, &Value::int(0))? {
            return Err(Error::InvalidArgument(format!("Parsed {name} are zero.")).into());
        }
    }
    immutable(c, &binary(c, Arith::Add, &old, &new)?)
}
