//! Accumulated source validation messages for each equation backend.
use super::*;
fn as_set(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    Ok(Value::Shared(
        set::from_items(c, set::Flavor::Set, crate::context::readers::list(c, v)?)?.object(),
    ))
}
fn empty_set(c: &Ctx<'_>) -> Result<Value> {
    Ok(Value::Shared(set::new(c, set::Flavor::Set)?.object()))
}
fn rows(c: &Ctx<'_>, v: &Value) -> Result<usize> {
    Ok(c.index(&item(c, &attr::get(c, v, "shape")?, 0)?, "rows")? as usize)
}
fn message(c: &Ctx<'_>, msgs: &Value, s: String) -> Result<()> {
    let f = base::global_value(
        c,
        "sympy.utilities.misc",
        "filldedent",
        Value::Builtin("_ph6_filldedent"),
    )?;
    let text = if matches!(f, Value::Builtin("_ph6_filldedent")) {
        Value::str(&bela_core::error_text::filldedent(&s))
    } else {
        base::construct(c, &f, vec![Value::str(&s)], vec![])?
    };
    attr::call(c, msgs, "append", vec![text])?;
    Ok(())
}
pub(super) fn validate(
    c: &Ctx<'_>,
    t: &Value,
    method: &Value,
    duplicates: &Value,
) -> Result<Value> {
    let msgs = source_list(c, vec![])?;
    let nh = rows(c, &attr::get(c, t, "holonomic_constraints")?)?;
    let nv = rows(c, &attr::get(c, t, "velocity_constraints")?)?;
    let nqdep = rows(c, &attr::get(c, t, "q_dep")?)?;
    let nudep = rows(c, &attr::get(c, t, "u_dep")?)?;
    let qs = as_set(c, &attr::get(c, t, "q")?)?;
    let us = as_set(c, &attr::get(c, t, "u")?)?;
    let nq = slot::len(c, &qs)?;
    let nu = slot::len(c, &us)?;
    if nqdep != nh {
        message(
            c,
            &msgs,
            format!(
                "\n            The number of dependent generalized coordinates {nqdep} should be\n            equal to the number of holonomic constraints {nh}."
            ),
        )?;
    }
    let missing = empty_set(c)?;
    let it = c.host.iterator(&attr::get(c, t, "joints")?)?;
    while let Some(j) = c.host.next_object(&it)? {
        let diff = attr::call(
            c,
            &as_set(c, &attr::get(c, &j, "coordinates")?)?,
            "difference",
            vec![qs.clone()],
        )?;
        attr::call(c, &missing, "update", vec![diff])?;
    }
    if slot::len(c, &missing)? != 0 {
        message(
            c,
            &msgs,
            format!(
                "\n            The generalized coordinates {} used in joints are not added\n            to the system.",
                c.host.to_str(&missing)?
            ),
        )?;
    }
    if is_subclass(c, method, "KanesMethod")? {
        let nk = slot::len(c, &attr::get(c, t, "kdes")?)?;
        let mk = empty_set(c)?;
        let mu = empty_set(c)?;
        let it = c.host.iterator(&attr::get(c, t, "joints")?)?;
        while let Some(j) = c.host.next_object(&it)? {
            attr::call(
                c,
                &mu,
                "update",
                vec![attr::call(
                    c,
                    &as_set(c, &attr::get(c, &j, "speeds")?)?,
                    "difference",
                    vec![us.clone()],
                )?],
            )?;
            let kdes = as_set(c, &attr::get(c, &j, "kdes")?)?;
            let exclude = binary(
                c,
                Arith::Add,
                &slice(c, &attr::get(c, t, "kdes")?)?,
                &slice(c, &negative(c, &attr::get(c, t, "kdes")?)?)?,
            )?;
            attr::call(
                c,
                &mk,
                "update",
                vec![attr::call(c, &kdes, "difference", vec![exclude])?],
            )?;
        }
        if slot::len(c, &mu)? != 0 {
            message(
                c,
                &msgs,
                format!(
                    "\n                The generalized speeds {} used in joints are not added\n                to the system.",
                    c.host.to_str(&mu)?
                ),
            )?;
        }
        if slot::len(c, &mk)? != 0 {
            message(
                c,
                &msgs,
                format!(
                    "\n                The kinematic differential equations {} used in\n                joints are not added to the system.",
                    c.host.to_str(&mk)?
                ),
            )?;
        }
        if nudep != nv {
            message(
                c,
                &msgs,
                format!(
                    "\n                The number of dependent generalized speeds {nudep} should be\n                equal to the number of velocity constraints {nv}."
                ),
            )?;
        }
        if nq > nu {
            message(
                c,
                &msgs,
                format!(
                    "\n                The number of generalized coordinates {nq} should be less than\n                or equal to the number of generalized speeds {nu}."
                ),
            )?;
        }
        if nu != nk {
            message(
                c,
                &msgs,
                format!(
                    "\n                The number of generalized speeds {nu} should be equal to the\n                number of kinematic differential equations {nk}."
                ),
            )?;
        }
    } else if is_subclass(c, method, "LagrangesMethod")? {
        let nqds = attr::call(
            c,
            &as_set(c, &attr::get(c, t, "u")?)?,
            "difference",
            vec![attr::call(
                c,
                &attr::get(c, t, "q")?,
                "diff",
                vec![time(c)?],
            )?],
        )?;
        let it = c.host.iterator(&attr::get(c, t, "joints")?)?;
        while let Some(j) = c.host.next_object(&it)? {
            let diff = attr::call(
                c,
                &as_set(c, &attr::get(c, &j, "speeds")?)?,
                "difference",
                vec![attr::call(
                    c,
                    &attr::get(c, t, "q")?,
                    "diff",
                    vec![time(c)?],
                )?],
            )?;
            attr::call(c, &nqds, "update", vec![diff])?;
        }
        if c.truthy(&nqds)? {
            message(
                c,
                &msgs,
                format!(
                    "\n                The generalized speeds {} are not supported by this\n                method. Only derivatives of the generalized coordinates are\n                supported. If these symbols are used in your expressions, then\n                this will result in wrong equations of motion.",
                    c.host.to_str(&nqds)?
                ),
            )?;
        }
        if c.truthy(&attr::get(c, t, "u_aux")?)? {
            message(
                c,
                &msgs,
                format!(
                    "\n                This method does not support auxiliary speeds. If these symbols\n                are used in your expressions, then this will result in wrong\n                equations of motion. The auxiliary speeds are {}.",
                    c.host.to_str(&attr::get(c, t, "u_aux")?)?
                ),
            )?;
        }
    } else {
        return Err(Error::NotImplemented(format!(
            "{} has not been implemented.",
            c.host.to_str(method)?
        ))
        .into());
    }
    if c.truthy(duplicates)? {
        for (name, prop) in [
            ("generalized coordinates", "q"),
            ("generalized speeds", "u"),
            ("auxiliary speeds", "u_aux"),
            ("bodies", "bodies"),
            ("joints", "joints"),
        ] {
            let seen = empty_set(c)?;
            let dup = empty_set(c)?;
            let it = c.host.iterator(&attr::get(c, t, prop)?)?;
            while let Some(x) = c.host.next_object(&it)? {
                if slot::contains(c, &seen, &x)? {
                    attr::call(c, &dup, "add", vec![x])?;
                } else {
                    attr::call(c, &seen, "add", vec![x])?;
                }
            }
            if slot::len(c, &dup)? != 0 {
                message(
                    c,
                    &msgs,
                    format!(
                        "\n                    The {name} {} exist multiple times within the\n                    system.",
                        c.host.to_str(&dup)?
                    ),
                )?;
            }
        }
    }
    if slot::len(c, &msgs)? != 0 {
        return Err(Error::InvalidArgument(c.string(
            &attr::call(c, &Value::str("\n"), "join", vec![msgs])?,
            "message",
        )?)
        .into());
    }
    Ok(Value::None)
}
