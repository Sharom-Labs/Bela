//! Fixed axes, body attachments, and intermediate frames.
use super::*;

pub fn to_vector(c: &Ctx<'_>, matrix: Value, frame: Value) -> Result<Value> {
    base::construct(
        c,
        &vector_class(c, "Vector")?,
        vec![native_list(vec![Value::Tuple(vec![matrix, frame])])],
        vec![],
    )
}
pub fn axis(c: &Ctx<'_>, axis: &Value, frames: &Value) -> Result<Value> {
    if none(c, axis) {
        return attr::get(c, &item(c, frames, 0)?, "x");
    }
    if !instance(c, axis, "Vector")? {
        return Err(Error::Type("Axis must be a Vector.".into()).into());
    }
    let iterator = c.host.iterator(frames)?;
    let mut reference = None;
    while let Some(frame) = c.host.next_object(&iterator)? {
        match attr::call(c, axis, "to_matrix", vec![frame.clone()]) {
            Ok(_) => {
                reference = Some(frame);
                break;
            }
            Err(error) if c.host.is_value_error(&error) => (),
            Err(error) => return Err(error),
        }
    }
    let Some(reference) = reference else {
        return Err(Error::InvalidArgument(
            "Axis cannot be expressed in one of the body's frames.".into(),
        )
        .into());
    };
    if !raw_ops::equal_objects(
        c,
        &attr::call(c, axis, "dt", vec![reference])?,
        &Value::int(0),
    )? {
        return Err(Error::InvalidArgument(
            "Axis cannot be time-varying when viewed from the associated body.".into(),
        )
        .into());
    }
    Ok(axis.clone())
}
pub fn rotation_axis(c: &Ctx<'_>, frame: &Value, axis: &Value) -> Result<Value> {
    let components = attr::call(c, axis, "to_matrix", vec![frame.clone()])?;
    let x = item(c, &components, 0)?;
    let y = item(c, &components, 1)?;
    let z = item(c, &components, 2)?;
    let nonzero = |value: &Value| {
        c.host
            .truthy(&c.host.rich_compare("!=", value, &Value::int(0))?)
    };
    if nonzero(&x)? {
        if nonzero(&y)? && nonzero(&z)? {
            return cross(c, axis.clone(), attr::get(c, frame, "x")?);
        }
        if nonzero(&z)? {
            return attr::get(c, frame, "y");
        }
        attr::get(c, frame, "z")
    } else if nonzero(&y)? {
        attr::get(c, frame, "x")
    } else {
        attr::get(c, frame, "y")
    }
}
pub fn aligned(
    c: &Ctx<'_>,
    frame: &Value,
    align: &Value,
    axis: &Value,
    name: &Value,
) -> Result<Value> {
    let frame = if instance(c, frame, "BodyBase")? {
        attr::get(c, frame, "frame")?
    } else {
        frame.clone()
    };
    let axis = if none(c, axis) {
        attr::get(c, &frame, "x")?
    } else {
        axis.clone()
    };
    let name = if none(c, name) {
        let original = strict_string(c, &attr::get(c, &frame, "name")?)?;
        let original = c.host.to_str(&original)?;
        Value::str(&format!(
            "{}_int_frame",
            original.strip_suffix("_frame").unwrap_or(&original)
        ))
    } else {
        name.clone()
    };
    let angle = attr::call(c, &axis, "angle_between", vec![align.clone()])?;
    let mut rotation = cross(c, axis.clone(), align.clone())?;
    let zero = base::construct(c, &vector_class(c, "Vector")?, vec![Value::int(0)], vec![])?;
    if raw_ops::equal_objects(c, &rotation, &zero)? && c.host.eq(&angle, &Value::int(0))? {
        return Ok(frame);
    }
    let pi = base::global_value(c, "sympy", "pi", Value::Expr(c.core.pi()))?;
    if c.host.eq(&angle, &pi)? {
        rotation = attr::call(
            c,
            &joint_class(c)?,
            "_choose_rotation_axis",
            vec![frame.clone(), align.clone()],
        )?;
    }
    let inter = base::construct(c, &vector_class(c, "ReferenceFrame")?, vec![name], vec![])?;
    attr::call(
        c,
        &inter,
        "orient_axis",
        vec![frame.clone(), rotation.clone(), angle],
    )?;
    let velocity = raw_ops::binary(c, Arith::Mul, &Value::int(0), &rotation)?;
    attr::call(c, &inter, "set_ang_vel", vec![frame, velocity])?;
    Ok(inter)
}
pub fn position(
    c: &Ctx<'_>,
    this: &Value,
    body: &Value,
    position: &Value,
    frame: &Value,
) -> Result<Value> {
    let frame = if none(c, frame) {
        attr::get(c, body, "frame")?
    } else {
        frame.clone()
    };
    if none(c, position) {
        return attr::get(c, body, "masscenter");
    }
    if !instance(c, position, "Point")? && !instance(c, position, "Vector")? {
        return Err(Error::Type("Attachment point must be a Point or Vector.".into()).into());
    }
    let position = if instance(c, position, "Vector")? {
        let center = attr::get(c, body, "masscenter")?;
        let name = c.host.to_str(&attr::get(c, this, "name")?)?;
        let body_name = c.host.to_str(&attr::get(c, body, "name")?)?;
        attr::call(
            c,
            &center,
            "locatenew",
            vec![
                Value::str(&format!("{name}_{body_name}_joint")),
                position.clone(),
            ],
        )?
    } else {
        position.clone()
    };
    let center = attr::get(c, body, "masscenter")?;
    let displacement = attr::call(c, &position, "pos_from", vec![center])?;
    let velocity = attr::call(c, &displacement, "dt", vec![frame])?;
    if !raw_ops::equal_objects(c, &velocity, &Value::int(0))? {
        return Err(Error::InvalidArgument(
            "Attachment point must be fixed to the associated body.".into(),
        )
        .into());
    }
    Ok(position)
}
pub fn frame(
    c: &Ctx<'_>,
    this: &Value,
    body: &Value,
    inter: &Value,
    frame: &Value,
) -> Result<Value> {
    let frame = if none(c, frame) {
        attr::get(c, body, "frame")?
    } else {
        frame.clone()
    };
    if none(c, inter) {
        return Ok(frame);
    }
    let inter = if instance(c, inter, "Vector")? {
        let name = c.host.to_str(&attr::get(c, this, "name")?)?;
        let body_name = c.host.to_str(&attr::get(c, body, "name")?)?;
        let class = joint_class(c)?;
        let method = attr::get(c, &class, "_create_aligned_interframe")?;
        base::construct(
            c,
            &method,
            vec![frame.clone(), inter.clone()],
            vec![(
                "frame_name".into(),
                Value::str(&format!("{name}_{body_name}_int_frame")),
            )],
        )?
    } else if !instance(c, inter, "ReferenceFrame")? {
        return Err(Error::Type("Interframe must be a ReferenceFrame.".into()).into());
    } else {
        inter.clone()
    };
    let velocity = attr::call(c, &inter, "ang_vel_in", vec![frame])?;
    if !raw_ops::equal_objects(c, &velocity, &Value::int(0))? {
        return Err(Error::InvalidArgument(format!(
            "Interframe {} is not fixed to body {}.",
            c.host.to_str(&inter)?,
            c.host.to_str(body)?
        ))
        .into());
    }
    let center = attr::get(c, body, "masscenter")?;
    attr::call(c, &center, "set_vel", vec![inter.clone(), Value::int(0)])?;
    Ok(inter)
}
