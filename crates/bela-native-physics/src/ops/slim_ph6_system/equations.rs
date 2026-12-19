//! Actuator loads and Kane/Lagrange equation backends.
use super::*;
pub(super) fn form(c: &Ctx<'_>, t: &Value, method: &Value, kwargs: &Value) -> Result<Value> {
    let original = attr::get(c, t, "loads")?;
    let extra = source_list(c, vec![])?;
    let it = c.host.iterator(&attr::get(c, t, "actuators")?)?;
    while let Some(act) = c.host.next_object(&it)? {
        let it = c.host.iterator(&attr::call(c, &act, "to_loads", vec![])?)?;
        while let Some(load) = c.host.next_object(&it)? {
            attr::call(c, &extra, "append", vec![load])?;
        }
    }
    let loads = binary(c, Arith::Add, &original, &tuple(c, &extra)?)?;
    let loads = if c.truthy(&loads)? {
        loads
    } else {
        Value::None
    };
    let kane = is_subclass(c, method, "KanesMethod")?;
    let lag = if kane {
        false
    } else {
        is_subclass(c, method, "LagrangesMethod")?
    };
    if !kane && !lag {
        return Err(Error::NotImplemented(format!(
            "{} has not been implemented.",
            c.host.to_str(method)?
        ))
        .into());
    }
    let disallowed: &[&str] = if kane {
        &[
            "frame",
            "q_ind",
            "u_ind",
            "kd_eqs",
            "q_dependent",
            "u_dependent",
            "u_auxiliary",
            "configuration_constraints",
            "velocity_constraints",
            "forcelist",
            "bodies",
        ]
    } else {
        &[
            "frame",
            "qs",
            "forcelist",
            "bodies",
            "hol_coneqs",
            "nonhol_coneqs",
            "Lagrangian",
        ]
    };
    let names = Value::Shared(
        set::from_items(
            c,
            set::Flavor::Set,
            disallowed.iter().map(|n| Value::str(n)).collect(),
        )?
        .object(),
    );
    let wrong = attr::call(c, &names, "intersection", vec![kwargs.clone()])?;
    if c.truthy(&wrong)? {
        return Err(Error::InvalidArgument(format!(
            "The following keyword arguments are not allowed to be overwritten in {}: {}.",
            c.host.to_str(&attr::get(c, method, "__name__")?)?,
            c.host.to_str(&wrong)?
        ))
        .into());
    }
    let kw = new_dict(c)?;
    let mappings: &[(&str, &str)] = if kane {
        &[
            ("frame", "frame"),
            ("q_ind", "q_ind"),
            ("u_ind", "u_ind"),
            ("kd_eqs", "kdes"),
            ("q_dependent", "q_dep"),
            ("u_dependent", "u_dep"),
            ("configuration_constraints", "holonomic_constraints"),
            ("velocity_constraints", "velocity_constraints"),
            ("u_auxiliary", "u_aux"),
        ]
    } else {
        &[("frame", "frame"), ("qs", "q")]
    };
    for (key, prop) in mappings {
        slot::set_item(c, &kw, Value::str(key), attr::get(c, t, prop)?)?;
    }
    slot::set_item(c, &kw, Value::str("forcelist"), loads)?;
    slot::set_item(c, &kw, Value::str("bodies"), attr::get(c, t, "bodies")?)?;
    if kane {
        slot::set_item(
            c,
            &kw,
            Value::str("explicit_kinematics"),
            Value::Bool(false),
        )?;
    } else {
        slot::set_item(
            c,
            &kw,
            Value::str("hol_coneqs"),
            attr::get(c, t, "holonomic_constraints")?,
        )?;
        slot::set_item(
            c,
            &kw,
            Value::str("nonhol_coneqs"),
            attr::get(c, t, "nonholonomic_constraints")?,
        )?;
    }
    attr::call(c, &kw, "update", vec![kwargs.clone()])?;
    if lag && !slot::contains(c, &kw, &Value::str("Lagrangian"))? {
        let args = source_list(c, vec![slot::get_item(c, &kw, &Value::str("frame"))?])?;
        attr::call(
            c,
            &args,
            "extend",
            vec![slot::get_item(c, &kw, &Value::str("bodies"))?],
        )?;
        let l = base::construct(
            c,
            &class(c, "Lagrangian")?,
            crate::context::readers::list(c, &args)?,
            vec![],
        )?;
        slot::set_item(c, &kw, Value::str("Lagrangian"), l)?;
    }
    attr::set(
        c,
        t,
        "_eom_method",
        base::construct(c, method, vec![], super::kwargs(c, &kw)?)?,
    )?;
    attr::call(c, &attr::get(c, t, "eom_method")?, "_form_eoms", vec![])
}
