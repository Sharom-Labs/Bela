//! Joint validation and frame/coordinate installation.
use super::*;
fn warning(c: &Ctx<'_>, message: &str, target: &str) -> Result<()> {
    let function = base::global_value(
        c,
        "sympy.utilities.exceptions",
        "sympy_deprecation_warning",
        Value::Builtin("_ph5_no_runtime_warning"),
    )?;
    if !matches!(function, Value::Builtin("_ph5_no_runtime_warning")) {
        base::construct(
            c,
            &function,
            vec![Value::str(message)],
            vec![
                ("deprecated_since_version".into(), Value::str("1.12")),
                ("active_deprecations_target".into(), Value::str(target)),
                ("stacklevel".into(), Value::int(4)),
            ],
        )?;
    }
    Ok(())
}
pub fn run(c: &Ctx<'_>, this: &Value, values: &Value) -> Result<Value> {
    let name = item(c, values, 0)?;
    if !c.host.builtin_type_is(&name, "str", false)? {
        return Err(Error::Type("Supply a valid name.".into()).into());
    }
    attr::set(c, this, "_name", name)?;
    for (index, field, label) in [(1, "_parent", "Parent"), (2, "_child", "Child")] {
        let body = item(c, values, index)?;
        if !instance(c, &body, "BodyBase")? {
            return Err(Error::Type(format!("{label} must be a body.")).into());
        }
        attr::set(c, this, field, body)?;
    }
    let mut pi = item(c, values, 7)?;
    let mut ci = item(c, values, 8)?;
    let pa = item(c, values, 9)?;
    let ca = item(c, values, 10)?;
    if !none(c, &pa) || !none(c, &ca) {
        warning(
            c,
            "\n                The parent_axis and child_axis arguments for the Joint classes\n                are deprecated. Instead use parent_interframe, child_interframe.\n                ",
            "deprecated-mechanics-joint-axis",
        )?;
        if none(c, &pi) {
            pi = pa.clone();
        }
        if none(c, &ci) {
            ci = ca.clone();
        }
    }
    for (bodyfield, inter, field) in [
        ("_parent", &pi, "_parent_frame"),
        ("_child", &ci, "_child_frame"),
    ] {
        let body = attr::get(c, this, bodyfield)?;
        let frame = if attr::has(c, &body, "frame")? {
            attr::get(c, &body, "frame")?
        } else if instance(c, inter, "ReferenceFrame")? {
            inter.clone()
        } else {
            let factory = vector_class(c, "ReferenceFrame")?;
            let name = c.host.to_str(&attr::get(c, this, "name")?)?;
            let body_name = c.host.to_str(&attr::get(c, &body, "name")?)?;
            base::construct(
                c,
                &factory,
                vec![Value::str(&format!("{name}_{body_name}_frame"))],
                vec![],
            )?
        };
        attr::set(c, this, field, frame)?;
    }
    let args = vec![
        attr::get(c, this, "_parent")?,
        pi,
        attr::get(c, this, "_parent_frame")?,
    ];
    attr::set(
        c,
        this,
        "_parent_interframe",
        attr::call(c, this, "_locate_joint_frame", args)?,
    )?;
    let args = vec![
        attr::get(c, this, "_child")?,
        ci,
        attr::get(c, this, "_child_frame")?,
    ];
    attr::set(
        c,
        this,
        "_child_interframe",
        attr::call(c, this, "_locate_joint_frame", args)?,
    )?;
    let args = vec![pa, attr::get(c, this, "_parent_frame")?];
    attr::set(c, this, "_parent_axis", attr::call(c, this, "_axis", args)?)?;
    let args = vec![ca, attr::get(c, this, "_child_frame")?];
    attr::set(c, this, "_child_axis", attr::call(c, this, "_axis", args)?)?;
    let mut pp = item(c, values, 5)?;
    let mut cp = item(c, values, 6)?;
    let ppos = item(c, values, 11)?;
    let cpos = item(c, values, 12)?;
    if !none(c, &ppos) || !none(c, &cpos) {
        warning(
            c,
            "\n                The parent_joint_pos and child_joint_pos arguments for the Joint\n                classes are deprecated. Instead use parent_point and child_point.\n                ",
            "deprecated-mechanics-joint-pos",
        )?;
        if none(c, &pp) {
            pp = ppos;
        }
        if none(c, &cp) {
            cp = cpos;
        }
    }
    let args = vec![
        attr::get(c, this, "_parent")?,
        pp,
        attr::get(c, this, "_parent_frame")?,
    ];
    attr::set(
        c,
        this,
        "_parent_point",
        attr::call(c, this, "_locate_joint_pos", args)?,
    )?;
    let args = vec![
        attr::get(c, this, "_child")?,
        cp,
        attr::get(c, this, "_child_frame")?,
    ];
    attr::set(
        c,
        this,
        "_child_point",
        attr::call(c, this, "_locate_joint_pos", args)?,
    )?;
    let args = vec![item(c, values, 3)?];
    attr::set(
        c,
        this,
        "_coordinates",
        attr::call(c, this, "_generate_coordinates", args)?,
    )?;
    let args = vec![item(c, values, 4)?];
    attr::set(
        c,
        this,
        "_speeds",
        attr::call(c, this, "_generate_speeds", args)?,
    )?;
    let validation = base::global_value(
        c,
        "sympy.physics.mechanics.functions",
        "_validate_coordinates",
        Value::Builtin("_ph5_native_validate"),
    )?;
    let coordinates = attr::get(c, this, "coordinates")?;
    let speeds = attr::get(c, this, "speeds")?;
    if matches!(validation, Value::Builtin("_ph5_native_validate")) {
        validate::validate(
            c,
            &coordinates,
            &speeds,
            &Value::Bool(true),
            &Value::Bool(true),
            &Value::None,
        )?;
    } else {
        base::construct(c, &validation, vec![coordinates, speeds], vec![])?;
    }
    attr::set(
        c,
        this,
        "_kdes",
        attr::call(c, this, "_generate_kdes", vec![])?,
    )?;
    for method in [
        "_orient_frames",
        "_set_angular_velocity",
        "_set_linear_velocity",
    ] {
        attr::call(c, this, method, vec![])?;
    }
    Ok(Value::None)
}
pub fn string(c: &Ctx<'_>, this: &Value, kind: &str) -> Result<Value> {
    if kind == "Joint" {
        return strict_string(c, &attr::get(c, this, "name")?);
    }
    let name = c.host.to_str(&attr::get(c, this, "name")?)?;
    let parent = c.host.to_str(&attr::get(c, this, "parent")?)?;
    let child = c.host.to_str(&attr::get(c, this, "child")?)?;
    Ok(Value::str(&format!(
        "{kind}: {name}  parent: {parent}  child: {child}"
    )))
}
