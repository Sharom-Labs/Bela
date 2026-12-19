//! Leaf constructor routing and coordinate views.
use super::*;

pub fn initialize(c: &Ctx<'_>, this: &Value, kind: &str, values: &Value) -> Result<Value> {
    let mut args = vec![
        this.clone(),
        item(c, values, 0)?,
        item(c, values, 1)?,
        item(c, values, 2)?,
    ];
    if kind == "PinJoint" || kind == "PrismaticJoint" {
        attr::set(c, this, "_joint_axis", item(c, values, 11)?)?;
        for index in 3..11 {
            args.push(item(c, values, index)?);
        }
        args.push(item(c, values, 12)?);
        args.push(item(c, values, 13)?);
    } else if kind == "CylindricalJoint" || kind == "PlanarJoint" {
        if kind == "CylindricalJoint" {
            attr::set(c, this, "_joint_axis", item(c, values, 11)?)?;
        }
        args.push(Value::Tuple(vec![item(c, values, 3)?, item(c, values, 4)?]));
        args.push(Value::Tuple(vec![item(c, values, 5)?, item(c, values, 6)?]));
        for index in 7..11 {
            args.push(item(c, values, index)?);
        }
        args.extend([Value::None, Value::None, Value::None, Value::None]);
    } else if kind == "SphericalJoint" {
        for (index, name) in [(9, "_rot_type"), (10, "_amounts"), (11, "_rot_order")] {
            attr::set(c, this, name, item(c, values, index)?)?;
        }
        for index in 3..9 {
            args.push(item(c, values, index)?);
        }
        args.extend([Value::None, Value::None, Value::None, Value::None]);
    } else {
        args.push(native_list(vec![]));
        args.push(native_list(vec![]));
        for index in 3..7 {
            args.push(item(c, values, index)?);
        }
        args.extend([Value::None, Value::None, Value::None, Value::None]);
    }
    let method = attr::get(c, &joint_class(c)?, "__init__")?;
    base::construct(c, &method, args, vec![])?;
    if kind == "WeldJoint" {
        let matrix = matrix_dimensions(c, 1, 0, vec![])?;
        attr::set(
            c,
            this,
            "_kdes",
            matrix_owner(c, attr::get(c, &matrix, "T")?)?,
        )?;
    }
    Ok(Value::None)
}
pub fn property(c: &Ctx<'_>, this: &Value, name: &str) -> Result<Value> {
    match name {
        "rotation_coordinate" => item(c, &attr::get(c, this, "coordinates")?, 0),
        "translation_coordinate" => item(c, &attr::get(c, this, "coordinates")?, 1),
        "rotation_speed" => item(c, &attr::get(c, this, "speeds")?, 0),
        "translation_speed" => item(c, &attr::get(c, this, "speeds")?, 1),
        "planar_coordinates" | "planar_speeds" => {
            let matrix = attr::get(
                c,
                this,
                if name == "planar_coordinates" {
                    "coordinates"
                } else {
                    "speeds"
                },
            )?;
            let slice = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
                start: Value::int(1),
                stop: Value::int(isize::MAX as i64),
                step: Value::int(1),
                original: None,
            }));
            slot::get_item(c, &matrix, &Value::Tuple(vec![slice, Value::int(0)]))
        }
        "rotation_axis" => attr::get(c, &attr::get(c, this, "parent_interframe")?, "x"),
        "planar_vectors" => {
            let y = attr::get(c, &attr::get(c, this, "parent_interframe")?, "y")?;
            let z = attr::get(c, &attr::get(c, this, "parent_interframe")?, "z")?;
            Ok(native_list(vec![y, z]))
        }
        _ => unreachable!(),
    }
}
