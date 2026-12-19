//! Joint orientation and angular/linear velocity relationships.
use super::*;
fn get(c: &Ctx<'_>, this: &Value, name: &str) -> Result<Value> {
    attr::get(c, this, name)
}
fn at(c: &Ctx<'_>, this: &Value, name: &str, index: usize) -> Result<Value> {
    item(c, &get(c, this, name)?, index)
}
fn mul(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, Arith::Mul, &a, &b)
}
fn normalize(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    attr::call(c, &get(c, this, "joint_axis")?, "normalize", vec![])
}
fn point_zero(c: &Ctx<'_>, this: &Value, point: &str, frame: &str) -> Result<()> {
    let point = get(c, this, point)?;
    attr::call(
        c,
        &point,
        "set_vel",
        vec![get(c, this, frame)?, Value::int(0)],
    )?;
    Ok(())
}
fn masscenter(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    get(c, &get(c, this, "child")?, "masscenter")
}
fn v2pt(c: &Ctx<'_>, this: &Value, point: &str, child_frame: &str) -> Result<()> {
    let center = masscenter(c, this)?;
    attr::call(
        c,
        &center,
        "v2pt_theory",
        vec![
            get(c, this, point)?,
            get(c, this, "_parent_frame")?,
            get(c, this, child_frame)?,
        ],
    )?;
    Ok(())
}
pub fn run(c: &Ctx<'_>, this: &Value, kind: &str, stage: &str) -> Result<Value> {
    match stage {
        "orient" => {
            if matches!(kind, "PinJoint" | "PrismaticJoint" | "CylindricalJoint") {
                let args = vec![
                    get(c, this, "joint_axis")?,
                    get(c, this, "parent_interframe")?,
                ];
                attr::set(c, this, "_joint_axis", attr::call(c, this, "_axis", args)?)?;
                let angle = if kind == "PrismaticJoint" {
                    Value::int(0)
                } else if kind == "CylindricalJoint" {
                    get(c, this, "rotation_coordinate")?
                } else {
                    at(c, this, "coordinates", 0)?
                };
                let child = get(c, this, "child_interframe")?;
                attr::call(
                    c,
                    &child,
                    "orient_axis",
                    vec![
                        get(c, this, "parent_interframe")?,
                        get(c, this, "joint_axis")?,
                        angle,
                    ],
                )?;
            } else if kind == "SphericalJoint" {
                let rot = get(c, this, "_rot_type")?;
                let upper = c.host.uppercase_object(&rot)?;
                if !c.host.eq(&upper, &Value::str("BODY"))?
                    && !c.host.eq(&upper, &Value::str("SPACE"))?
                {
                    return Err(Error::NotImplemented(format!("Rotation type \"{}\" is not implemented. Implemented rotation types are: ('BODY', 'SPACE')",c.host.to_str(&rot)?)).into());
                }
                let amounts = get(c, this, "_amounts")?;
                let amounts = if none(c, &amounts) {
                    get(c, this, "coordinates")?
                } else {
                    amounts
                };
                let child = get(c, this, "child_interframe")?;
                attr::call(
                    c,
                    &child,
                    "orient",
                    vec![
                        get(c, this, "parent_interframe")?,
                        rot,
                        amounts,
                        get(c, this, "_rot_order")?,
                    ],
                )?;
            } else {
                let (axis, angle) = if kind == "PlanarJoint" {
                    (
                        get(c, this, "rotation_axis")?,
                        get(c, this, "rotation_coordinate")?,
                    )
                } else {
                    (
                        get(c, &get(c, this, "parent_interframe")?, "x")?,
                        Value::int(0),
                    )
                };
                let child = get(c, this, "child_interframe")?;
                attr::call(
                    c,
                    &child,
                    "orient_axis",
                    vec![get(c, this, "parent_interframe")?, axis, angle],
                )?;
            }
        }
        "angular" => {
            let velocity = if kind == "PinJoint" {
                mul(c, at(c, this, "speeds", 0)?, normalize(c, this)?)?
            } else if kind == "CylindricalJoint" {
                mul(c, get(c, this, "rotation_speed")?, normalize(c, this)?)?
            } else if kind == "PlanarJoint" {
                mul(
                    c,
                    get(c, this, "rotation_speed")?,
                    get(c, this, "rotation_axis")?,
                )?
            } else if kind == "SphericalJoint" {
                let dict = crate::object::dict::new(crate::object::dict::Flavor::Dict);
                let q = c.host.iterator(&get(c, this, "coordinates")?)?;
                let u = c.host.iterator(&get(c, this, "speeds")?)?;
                loop {
                    // Rust's original zip obtains both Result items before q?;
                    // an exhausted u can suppress q's iterator exception.
                    let next_q = c.host.next_object(&q);
                    if matches!(&next_q, Ok(None)) {
                        break;
                    }
                    let next_u = c.host.next_object(&u);
                    if matches!(&next_u, Ok(None)) {
                        break;
                    }
                    let q = next_q?.expect("non-exhausted coordinate");
                    let derivative = attr::call(c, &q, "diff", vec![time(c)?])?;
                    let u = next_u?.expect("non-exhausted speed");
                    crate::object::dict::set_item(c, &dict, derivative, u)?;
                }
                let child = get(c, this, "child_interframe")?;
                let omega = attr::call(
                    c,
                    &child,
                    "ang_vel_in",
                    vec![get(c, this, "parent_interframe")?],
                )?;
                attr::call(c, &omega, "xreplace", vec![Value::Shared(dict.object())])?
            } else {
                Value::int(0)
            };
            let child = get(c, this, "child_interframe")?;
            attr::call(
                c,
                &child,
                "set_ang_vel",
                vec![get(c, this, "parent_interframe")?, velocity],
            )?;
        }
        "linear" => {
            if kind == "PrismaticJoint" {
                let axis = normalize(c, this)?;
                let child = get(c, this, "child_point")?;
                let parent = get(c, this, "parent_point")?;
                let position = mul(c, at(c, this, "coordinates", 0)?, axis.clone())?;
                attr::call(c, &child, "set_pos", vec![parent, position])?;
                point_zero(c, this, "parent_point", "_parent_frame")?;
                point_zero(c, this, "child_point", "_child_frame")?;
                let child = get(c, this, "child_point")?;
                let frame = get(c, this, "_parent_frame")?;
                let velocity = mul(c, at(c, this, "speeds", 0)?, axis.clone())?;
                attr::call(c, &child, "set_vel", vec![frame, velocity])?;
                let center = masscenter(c, this)?;
                let frame = get(c, this, "_parent_frame")?;
                let velocity = mul(c, at(c, this, "speeds", 0)?, axis)?;
                attr::call(c, &center, "set_vel", vec![frame, velocity])?;
            } else if kind == "CylindricalJoint" {
                let child = get(c, this, "child_point")?;
                let parent = get(c, this, "parent_point")?;
                let position = mul(
                    c,
                    get(c, this, "translation_coordinate")?,
                    normalize(c, this)?,
                )?;
                attr::call(c, &child, "set_pos", vec![parent, position])?;
                point_zero(c, this, "parent_point", "_parent_frame")?;
                point_zero(c, this, "child_point", "_child_frame")?;
                let child = get(c, this, "child_point")?;
                let frame = get(c, this, "_parent_frame")?;
                let velocity = mul(c, get(c, this, "translation_speed")?, normalize(c, this)?)?;
                attr::call(c, &child, "set_vel", vec![frame, velocity])?;
                v2pt(c, this, "child_point", "child_interframe")?;
            } else if kind == "PlanarJoint" {
                let first = mul(
                    c,
                    at(c, this, "planar_coordinates", 0)?,
                    at(c, this, "planar_vectors", 0)?,
                )?;
                let second = mul(
                    c,
                    at(c, this, "planar_coordinates", 1)?,
                    at(c, this, "planar_vectors", 1)?,
                )?;
                let position = raw_ops::binary(c, Arith::Add, &first, &second)?;
                let child = get(c, this, "child_point")?;
                attr::call(
                    c,
                    &child,
                    "set_pos",
                    vec![get(c, this, "parent_point")?, position],
                )?;
                point_zero(c, this, "parent_point", "parent_interframe")?;
                point_zero(c, this, "child_point", "child_interframe")?;
                let first = mul(
                    c,
                    at(c, this, "planar_speeds", 0)?,
                    at(c, this, "planar_vectors", 0)?,
                )?;
                let second = mul(
                    c,
                    at(c, this, "planar_speeds", 1)?,
                    at(c, this, "planar_vectors", 1)?,
                )?;
                let velocity = raw_ops::binary(c, Arith::Add, &first, &second)?;
                let child = get(c, this, "child_point")?;
                attr::call(
                    c,
                    &child,
                    "set_vel",
                    vec![get(c, this, "_parent_frame")?, velocity],
                )?;
                v2pt(c, this, "child_point", "_child_frame")?;
            } else {
                let child = get(c, this, "child_point")?;
                attr::call(
                    c,
                    &child,
                    "set_pos",
                    vec![get(c, this, "parent_point")?, Value::int(0)],
                )?;
                point_zero(c, this, "parent_point", "_parent_frame")?;
                point_zero(c, this, "child_point", "_child_frame")?;
                if kind == "WeldJoint" {
                    let center = masscenter(c, this)?;
                    attr::call(
                        c,
                        &center,
                        "set_vel",
                        vec![get(c, this, "_parent_frame")?, Value::int(0)],
                    )?;
                } else {
                    v2pt(c, this, "parent_point", "_child_frame")?;
                }
            }
        }
        _ => unreachable!(),
    }
    Ok(Value::None)
}
