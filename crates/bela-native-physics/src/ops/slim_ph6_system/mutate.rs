//! Source mutation ordering: reset is performed by the calling decorator.
use super::*;
fn assign(c: &Ctx<'_>, t: &Value, pair: &Value, q: bool) -> Result<()> {
    attr::set(c, t, if q { "_q_ind" } else { "_u_ind" }, item(c, pair, 0)?)?;
    attr::set(c, t, if q { "_q_dep" } else { "_u_dep" }, item(c, pair, 1)?)
}
fn expressions(name: &str) -> (&str, &str) {
    match name {
        "kdes" => ("_kdes", "kinematic differential equations"),
        "holonomic_constraints" => ("_hol_coneqs", "holonomic constraints"),
        "nonholonomic_constraints" => ("_nonhol_coneqs", "nonholonomic constraints"),
        _ => ("_vel_constrs", "velocity constraints"),
    }
}
fn parsed_loads(c: &Ctx<'_>, loads: &Value) -> Result<Value> {
    let out = source_list(c, vec![])?;
    let parse = base::global_value(
        c,
        "sympy.physics.mechanics.loads",
        "_parse_load",
        Value::Builtin("_slim_ph5_parse_load"),
    )?;
    let it = c.host.iterator(loads)?;
    while let Some(l) = c.host.next_object(&it)? {
        attr::call(
            c,
            &out,
            "append",
            vec![base::construct(c, &parse, vec![l], vec![])?],
        )?;
    }
    Ok(out)
}
pub(super) fn set(c: &Ctx<'_>, t: &Value, name: &str, value: &Value) -> Result<Value> {
    let empty = source_list(c, vec![])?;
    if name == "velocity_constraints" && none(c, value) {
        attr::set(c, t, "_vel_constrs", Value::None)?;
        return Ok(Value::None);
    }
    let objects = attr::call(c, t, "_objects_to_list", vec![value.clone()])?;
    match name {
        "bodies" | "actuators" | "joints" => {
            let (kind, label, type_name) = match name {
                "bodies" => ("BodyBase", "Bodies", "bodies"),
                "actuators" => ("ActuatorBase", "Actuators", "actuators"),
                _ => ("Joint", "Joints", "joints"),
            };
            attr::call(
                c,
                t,
                "_check_objects",
                vec![
                    objects.clone(),
                    empty,
                    class(c, kind)?,
                    Value::str(label),
                    Value::str(type_name),
                ],
            )?;
            if name == "joints" {
                attr::set(c, t, "_joints", source_list(c, vec![])?)?;
                attr::call(
                    c,
                    t,
                    "add_joints",
                    crate::context::readers::list(c, &objects)?,
                )?;
            } else {
                attr::set(c, t, &format!("_{name}"), objects)?;
            }
        }
        "loads" => {
            let result = parsed_loads(c, &objects)?;
            attr::set(c, t, "_loads", result)?;
        }
        "q_ind" | "q_dep" | "u_ind" | "u_dep" => {
            let q = name.starts_with('q');
            let ind = name.ends_with("ind");
            let oi = if ind {
                empty.clone()
            } else {
                attr::get(c, t, if q { "q_ind" } else { "u_ind" })?
            };
            let od = if ind {
                attr::get(c, t, if q { "q_dep" } else { "u_dep" })?
            } else {
                empty
            };
            let pair = attr::call(
                c,
                t,
                "_parse_coordinates",
                vec![
                    objects,
                    Value::Bool(ind),
                    oi,
                    od,
                    Value::str(if q { "coordinates" } else { "speeds" }),
                ],
            )?;
            assign(c, t, &pair, q)?;
        }
        "u_aux" => {
            let pair = attr::call(
                c,
                t,
                "_parse_coordinates",
                vec![
                    objects,
                    Value::Bool(true),
                    empty.clone(),
                    empty,
                    Value::str("u_auxiliary"),
                ],
            )?;
            attr::set(c, t, "_u_aux", item(c, &pair, 0)?)?;
        }
        _ => {
            let (field, label) = expressions(name);
            attr::set(
                c,
                t,
                field,
                attr::call(
                    c,
                    t,
                    "_parse_expressions",
                    vec![objects, empty, Value::str(label)],
                )?,
            )?;
        }
    }
    Ok(Value::None)
}
pub(super) fn add(
    c: &Ctx<'_>,
    t: &Value,
    name: &str,
    values: &Value,
    independent: &Value,
) -> Result<Value> {
    match name {
        "coordinates" | "speeds" => {
            let q = name == "coordinates";
            let pair = attr::call(
                c,
                t,
                "_parse_coordinates",
                vec![
                    values.clone(),
                    independent.clone(),
                    attr::get(c, t, if q { "q_ind" } else { "u_ind" })?,
                    attr::get(c, t, if q { "q_dep" } else { "u_dep" })?,
                    Value::str(name),
                ],
            )?;
            assign(c, t, &pair, q)?;
        }
        "auxiliary_speeds" => {
            let pair = attr::call(
                c,
                t,
                "_parse_coordinates",
                vec![
                    values.clone(),
                    Value::Bool(true),
                    attr::get(c, t, "_u_aux")?,
                    source_list(c, vec![])?,
                    Value::str("u_auxiliary"),
                ],
            )?;
            attr::set(c, t, "_u_aux", item(c, &pair, 0)?)?;
        }
        "kdes" | "holonomic_constraints" | "nonholonomic_constraints" => {
            let (field, label) = expressions(name);
            let old = attr::get(c, t, if name == "kdes" { "kdes" } else { field })?;
            let out = base::construct(
                c,
                &attr::get(c, t, "_parse_expressions")?,
                vec![values.clone(), old, Value::str(label)],
                vec![("check_negatives".into(), Value::Bool(true))],
            )?;
            attr::set(c, t, field, out)?;
        }
        "loads" => {
            let parsed = parsed_loads(c, values)?;
            attr::call(c, &attr::get(c, t, "_loads")?, "extend", vec![parsed])?;
        }
        "bodies" | "actuators" | "joints" => {
            let (kind, label) = match name {
                "bodies" => ("BodyBase", "Bodies"),
                "actuators" => ("ActuatorBase", "Actuators"),
                _ => ("Joint", "Joints"),
            };
            attr::call(
                c,
                t,
                "_check_objects",
                vec![
                    values.clone(),
                    attr::get(c, t, name)?,
                    class(c, kind)?,
                    Value::str(label),
                    Value::str(name),
                ],
            )?;
            attr::call(
                c,
                &attr::get(c, t, &format!("_{name}"))?,
                "extend",
                vec![values.clone()],
            )?;
            if name == "joints" {
                let fields = [new_dict(c)?, new_dict(c)?, new_dict(c)?, new_dict(c)?];
                let it = c.host.iterator(values)?;
                while let Some(j) = c.host.next_object(&it)? {
                    for (i, name) in ["coordinates", "speeds", "kdes"].into_iter().enumerate() {
                        let it = c.host.iterator(&attr::get(c, &j, name)?)?;
                        while let Some(s) = c.host.next_object(&it)? {
                            slot::set_item(c, &fields[i], s, Value::None)?;
                        }
                    }
                    for name in ["parent", "child"] {
                        slot::set_item(c, &fields[3], attr::get(c, &j, name)?, Value::None)?;
                    }
                }
                let exclude = [
                    attr::get(c, t, "q")?,
                    attr::get(c, t, "u")?,
                    binary(
                        c,
                        Arith::Add,
                        &slice(c, &attr::get(c, t, "kdes")?)?,
                        &slice(c, &negative(c, &attr::get(c, t, "kdes")?)?)?,
                    )?,
                    attr::get(c, t, "bodies")?,
                ];
                for (dict, exclude) in fields.iter().zip(exclude) {
                    let it = c.host.iterator(&exclude)?;
                    while let Some(value) = c.host.next_object(&it)? {
                        if slot::contains(c, dict, &value)? {
                            slot::del_item(c, dict, &value)?;
                        }
                    }
                }
                for (i, method) in ["add_coordinates", "add_speeds", "add_kdes", "add_bodies"]
                    .into_iter()
                    .enumerate()
                {
                    let vals = source_list(c, vec![])?;
                    let keys = attr::call(c, &fields[i], "keys", vec![])?;
                    let it = c.host.iterator(&keys)?;
                    while let Some(value) = c.host.next_object(&it)? {
                        if i != 2 || !raw_ops::equal_objects(c, &value, &Value::int(0))? {
                            attr::call(c, &vals, "append", vec![value])?;
                        }
                    }
                    attr::call(c, t, method, crate::context::readers::list(c, &vals)?)?;
                }
            }
        }
        _ => unreachable!(),
    }
    Ok(Value::None)
}
pub(super) fn gravity(c: &Ctx<'_>, t: &Value, acc: &Value) -> Result<Value> {
    let args = source_list(c, vec![acc.clone()])?;
    attr::call(c, &args, "extend", vec![attr::get(c, t, "bodies")?])?;
    let gravity = base::global_value(
        c,
        "sympy.physics.mechanics.loads",
        "gravity",
        Value::Builtin("gravity"),
    )?;
    let loads = base::construct(
        c,
        &gravity,
        crate::context::readers::list(c, &args)?,
        vec![],
    )?;
    attr::call(c, t, "add_loads", crate::context::readers::list(c, &loads)?)?;
    Ok(Value::None)
}
