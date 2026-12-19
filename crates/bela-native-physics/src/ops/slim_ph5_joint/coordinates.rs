//! Dynamic coordinates, speeds, and kinematic differential equations.
use super::*;

pub fn fill(
    c: &Ctx<'_>,
    this: &Value,
    coords: &Value,
    n: i64,
    label: &Value,
    offset: i64,
    number_single: &Value,
) -> Result<Value> {
    // Capture the module's dynamicsymbol factory before any label/iterator callbacks.
    let factory = dynamic_factory(c)?;
    let create = |number| {
        let name = c.host.to_str(&attr::get(c, this, "name")?)?;
        let text = if n == 1 && !c.host.truthy(number_single)? {
            format!("{}_{name}", c.host.to_str(label)?)
        } else {
            format!("{}{number}_{name}", c.host.to_str(label)?)
        };
        invoke_dynamic(c, &factory, text)
    };
    let name = if c.host.eq(label, &Value::str("q"))? {
        "generalized coordinate"
    } else {
        "generalized speed"
    };
    let mut result = Vec::new();
    let coords = if none(c, coords) {
        native_list(vec![])
    } else if !c.host.iterable(coords)? {
        native_list(vec![coords.clone()])
    } else {
        coords.clone()
    };
    let count = slot::len(c, &coords)? as i64;
    if count != 0 && count != n {
        return Err(Error::InvalidArgument(format!(
            "Expected {n} {name}s, instead got {count} {name}s."
        ))
        .into());
    }
    let applied = base::global_value(
        c,
        "sympy.core.function",
        "AppliedUndef",
        Value::Class("sympy.core.function.AppliedUndef".into()),
    )?;
    let derivative = base::global_value(
        c,
        "sympy",
        "Derivative",
        Value::Class("sympy.core.function.Derivative".into()),
    )?;
    let iterator = c.host.iterator(&coords)?;
    let mut index = 0;
    while let Some(coord) = c.host.next_object(&iterator)? {
        if none(c, &coord) {
            result.push(create(index + offset)?);
        } else if c.host.instance_of(&coord, &applied)?
            || c.host.instance_of(&coord, &derivative)?
        {
            result.push(coord);
        } else {
            return Err(Error::Type(format!(
                "The {name} {} should have been a dynamicsymbol.",
                c.host.to_str(&coord)?
            ))
            .into());
        }
        index += 1;
    }
    for index in count + offset..n + offset {
        result.push(create(index)?);
    }
    matrix_list(c, result)
}
pub fn generate(
    c: &Ctx<'_>,
    this: &Value,
    value: &Value,
    kind: &str,
    label: &str,
) -> Result<Value> {
    if kind == "WeldJoint" {
        return empty(c);
    }
    if kind == "PlanarJoint" {
        let rotation_args = vec![item(c, value, 0)?, Value::int(1), Value::str(label)];
        let method = attr::get(c, this, "_fill_coordinate_list")?;
        let rotation = base::construct(
            c,
            &method,
            rotation_args,
            vec![("number_single".into(), Value::Bool(true))],
        )?;
        let planar = attr::call(
            c,
            this,
            "_fill_coordinate_list",
            vec![
                item(c, value, 1)?,
                Value::int(2),
                Value::str(label),
                Value::int(1),
            ],
        )?;
        let joined = attr::call(c, &rotation, "col_join", vec![planar])?;
        return matrix_owner(c, joined);
    }
    let n = if kind == "CylindricalJoint" {
        2
    } else if kind == "SphericalJoint" {
        if label == "u" {
            slot::len(c, &attr::get(c, this, "coordinates")?)?
        } else {
            3
        }
    } else {
        1
    };
    attr::call(
        c,
        this,
        "_fill_coordinate_list",
        vec![value.clone(), Value::int(n as i64), Value::str(label)],
    )
}
pub fn kdes(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let mut result = Vec::new();
    let q = attr::get(c, this, "coordinates")?;
    let u = attr::get(c, this, "speeds")?;
    for index in 0..slot::len(c, &q)? {
        let q = item(c, &q, index)?;
        let derivative = attr::call(c, &q, "diff", vec![time(c)?])?;
        let negative = raw_ops::negate(c, &derivative)?;
        result.push(raw_ops::binary(
            c,
            Arith::Add,
            &negative,
            &item(c, &u, index)?,
        )?);
    }
    matrix_list(c, result)
}
