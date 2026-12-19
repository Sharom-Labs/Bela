//! Source-ordered coordinate, kinematic and constraint initialization.
use super::*;
pub(super) fn initialize(c: &Ctx<'_>, this: &Value, v: &Value) -> Result<Value> {
    let mut qi = item(c, v, 1)?;
    let mut kd = item(c, v, 3)?;
    if !c.truthy(&qi)? {
        let dyns = base::global_value(
            c,
            "sympy.physics.vector.functions",
            "dynamicsymbols",
            Value::Builtin("dynamicsymbols"),
        )?;
        qi = source_list(
            c,
            vec![base::construct(
                c,
                &dyns,
                vec![Value::str("dummy_q")],
                vec![],
            )?],
        )?;
        kd = source_list(
            c,
            vec![base::construct(
                c,
                &dyns,
                vec![Value::str("dummy_kd")],
                vec![],
            )?],
        )?;
    }
    let frame = item(c, v, 0)?;
    if !instance(c, &frame, "ReferenceFrame")? {
        return Err(Error::Type("An inertial ReferenceFrame must be supplied".into()).into());
    }
    attr::set(c, this, "_inertial", frame)?;
    attr::set(c, this, "_fr", Value::None)?;
    attr::set(c, this, "_frstar", Value::None)?;
    for (name, i) in [
        ("_forcelist", 11),
        ("_bodylist", 10),
        ("explicit_kinematics", 12),
        ("_constraint_solver", 14),
    ] {
        attr::set(c, this, name, item(c, v, i)?)?;
    }
    attr::call(
        c,
        this,
        "_initialize_vectors",
        vec![
            qi,
            item(c, v, 4)?,
            item(c, v, 2)?,
            item(c, v, 6)?,
            item(c, v, 9)?,
        ],
    )?;
    validate(c, vec![attr::get(c, this, "q")?, attr::get(c, this, "u")?])?;
    attr::call(
        c,
        this,
        "_initialize_kindiffeq_matrices",
        vec![kd, item(c, v, 13)?],
    )?;
    attr::call(
        c,
        this,
        "_initialize_constraint_matrices",
        vec![
            item(c, v, 5)?,
            item(c, v, 7)?,
            item(c, v, 8)?,
            item(c, v, 14)?,
        ],
    )?;
    Ok(Value::None)
}
pub(super) fn vectors(
    c: &Ctx<'_>,
    this: &Value,
    qi: &Value,
    qd: &Value,
    ui: &Value,
    ud: &Value,
    ua: &Value,
) -> Result<Value> {
    let qd = optional(c, qd)?;
    if !iterable(c, qi)? {
        return Err(Error::Type("Generalized coordinates must be an iterable.".into()).into());
    }
    if !iterable(c, &qd)? {
        return Err(Error::Type("Dependent coordinates must be an iterable.".into()).into());
    }
    let qi = matrix(c, qi)?;
    attr::set(c, this, "_qdep", qd.clone())?;
    attr::set(c, this, "_q", stacked(c, &[qi, qd])?)?;
    attr::set(
        c,
        this,
        "_qdot",
        own(
            c,
            attr::call(c, &attr::get(c, this, "q")?, "diff", vec![time(c)?])?,
        )?,
    )?;
    let ud = optional(c, ud)?;
    if !iterable(c, ui)? {
        return Err(Error::Type("Generalized speeds must be an iterable.".into()).into());
    }
    if !iterable(c, &ud)? {
        return Err(Error::Type("Dependent speeds must be an iterable.".into()).into());
    }
    let ui = matrix(c, ui)?;
    attr::set(c, this, "_udep", ud.clone())?;
    attr::set(c, this, "_u", stacked(c, &[ui, ud])?)?;
    attr::set(
        c,
        this,
        "_udot",
        own(
            c,
            attr::call(c, &attr::get(c, this, "u")?, "diff", vec![time(c)?])?,
        )?,
    )?;
    attr::set(c, this, "_uaux", optional(c, ua)?)?;
    Ok(Value::None)
}
pub(super) fn kindiff(
    c: &Ctx<'_>,
    this: &Value,
    kdeqs: &Value,
    linear_solver: &Value,
) -> Result<Value> {
    let solver = solver(c, linear_solver)?;
    if c.truthy(kdeqs)? {
        if slot::len(c, &attr::get(c, this, "q")?)? != slot::len(c, kdeqs)? {
            return Err(Error::InvalidArgument("There must be an equal number of kinematic differential equations and coordinates.".into()).into());
        }
        let u = attr::get(c, this, "u")?;
        let qdot = attr::get(c, this, "_qdot")?;
        let kdeqs = matrix(c, kdeqs)?;
        let uz = zero_map(c, &u)?;
        let uaz = zero_map(c, &attr::get(c, this, "_uaux")?)?;
        let qz = zero_map(c, &qdot)?;
        let kku = attr::call(c, &kdeqs, "jacobian", vec![u.clone()])?;
        let kkq = attr::call(c, &kdeqs, "jacobian", vec![qdot.clone()])?;
        let fk = xreplace(c, &xreplace(c, &kdeqs, &uz)?, &qz)?;
        let joined = attr::call(
            c,
            &attr::call(c, &kku, "row_join", vec![kkq.clone()])?,
            "row_join",
            vec![fk.clone()],
        )?;
        let dyns = function(c, "find_dynamicsymbols", vec![joined])?;
        let nonlin = source_list(c, vec![])?;
        let variables = binary(c, Arith::Add, &list_slice(c, &u)?, &list_slice(c, &qdot)?)?;
        let it = c.host.iterator(&variables)?;
        while let Some(vari) = c.host.next_object(&it)? {
            if slot::contains(c, &dyns, &vari)? {
                attr::call(c, &nonlin, "append", vec![vari])?;
            }
        }
        if slot::len(c, &nonlin)? != 0 {
            return Err(Error::InvalidArgument(format!("The provided kinematic differential equations are nonlinear in {}. They must be linear in the generalized speeds and derivatives of the generalized coordinates.", c.host.to_str(&nonlin)?)).into());
        }
        attr::set(c, this, "_f_k_implicit", own(c, xreplace(c, &fk, &uaz)?)?)?;
        attr::set(c, this, "_k_ku_implicit", own(c, xreplace(c, &kku, &uaz)?)?)?;
        attr::set(c, this, "_k_kqdot_implicit", own(c, kkq.clone())?)?;
        let fke = base::construct(c, &solver, vec![kkq.clone(), fk], vec![])?;
        let kkue = base::construct(c, &solver, vec![kkq, kku], vec![])?;
        let values = negative(
            c,
            &binary(c, Arith::Add, &binary(c, Arith::Mul, &kkue, &u)?, &fke)?,
        )?;
        let map = new_dict(c)?;
        let keys = c.host.iterator(&qdot)?;
        let vals = c.host.iterator(&values)?;
        while let Some(k) = c.host.next_object(&keys)? {
            let Some(v) = c.host.next_object(&vals)? else {
                break;
            };
            slot::set_item(c, &map, k, v)?;
        }
        attr::set(c, this, "_qdot_u_map", map)?;
        attr::set(c, this, "_f_k", own(c, xreplace(c, &fke, &uaz)?)?)?;
        attr::set(c, this, "_k_ku", own(c, xreplace(c, &kkue, &uaz)?)?)?;
        attr::set(
            c,
            this,
            "_k_kqdot",
            own(
                c,
                root_function(c, "eye", vec![Value::int(slot::len(c, &qdot)? as i64)])?,
            )?,
        )?;
    } else {
        attr::set(c, this, "_qdot_u_map", Value::None)?;
        for (a, b) in [
            ("_f_k_implicit", "_f_k"),
            ("_k_ku_implicit", "_k_ku"),
            ("_k_kqdot_implicit", "_k_kqdot"),
        ] {
            let v = empty(c)?;
            attr::set(c, this, a, v.clone())?;
            attr::set(c, this, b, v)?;
        }
    }
    Ok(Value::None)
}
pub(super) fn constraints(
    c: &Ctx<'_>,
    this: &Value,
    config: &Value,
    vel: &Value,
    acc: &Value,
    linear_solver: &Value,
) -> Result<Value> {
    let solver = solver(c, linear_solver)?;
    let o = slot::len(c, &attr::get(c, this, "u")?)?;
    let m = slot::len(c, &attr::get(c, this, "_udep")?)?;
    let p = o - m;
    let config = optional(c, config)?;
    if slot::len(c, &attr::get(c, this, "_qdep")?)? != slot::len(c, &config)? {
        return Err(Error::InvalidArgument(
            "There must be an equal number of dependent coordinates and configuration constraints."
                .into(),
        )
        .into());
    }
    attr::set(c, this, "_f_h", optional(c, &config)?)?;
    let mut vel = optional(c, vel)?;
    let mut acc = optional(c, acc)?;
    if slot::len(c, &vel)? != m {
        return Err(Error::InvalidArgument(
            "There must be an equal number of dependent speeds and velocity constraints.".into(),
        )
        .into());
    }
    if c.truthy(&acc)? && slot::len(c, &acc)? != m {
        return Err(Error::InvalidArgument(
            "There must be an equal number of dependent speeds and acceleration constraints."
                .into(),
        )
        .into());
    }
    if c.truthy(&vel)? {
        let map = attr::get(c, this, "_qdot_u_map")?;
        if !none(c, &map) {
            vel = function(c, "msubs", vec![vel, map.clone()])?;
        }
        let linear = base::global_value(
            c,
            "sympy",
            "linear_eq_to_matrix",
            Value::Builtin("linear_eq_to_matrix"),
        )?;
        let pair = base::construct(
            c,
            &linear,
            vec![vel, list_slice(c, &attr::get(c, this, "u")?)?],
            vec![],
        )?;
        attr::set(c, this, "_k_nh", own(c, item(c, &pair, 0)?)?)?;
        attr::set(c, this, "_f_nh", own(c, negative(c, &item(c, &pair, 1)?)?)?)?;
        if !c.truthy(&acc)? {
            let mut fdnh = binary(
                c,
                Arith::Add,
                &binary(
                    c,
                    Arith::Mul,
                    &attr::call(c, &attr::get(c, this, "_k_nh")?, "diff", vec![time(c)?])?,
                    &attr::get(c, this, "u")?,
                )?,
                &attr::call(c, &attr::get(c, this, "_f_nh")?, "diff", vec![time(c)?])?,
            )?;
            if !none(c, &map) {
                fdnh = function(c, "msubs", vec![fdnh, map.clone()])?;
            }
            attr::set(c, this, "_f_dnh", own(c, fdnh)?)?;
            attr::set(c, this, "_k_dnh", attr::get(c, this, "_k_nh")?)?;
        } else {
            if !none(c, &map) {
                acc = function(c, "msubs", vec![acc, map])?;
            }
            let pair = base::construct(
                c,
                &linear,
                vec![acc, list_slice(c, &attr::get(c, this, "_udot")?)?],
                vec![],
            )?;
            attr::set(c, this, "_k_dnh", own(c, item(c, &pair, 0)?)?)?;
            attr::set(
                c,
                this,
                "_f_dnh",
                own(c, negative(c, &item(c, &pair, 1)?)?)?,
            )?;
        }
        let bi = columns(c, &attr::get(c, this, "_k_nh")?, 0, p)?;
        let bd = columns(c, &attr::get(c, this, "_k_nh")?, p, o)?;
        attr::set(
            c,
            this,
            "_Ars",
            own(
                c,
                negative(c, &base::construct(c, &solver, vec![bd, bi], vec![])?)?,
            )?,
        )?;
    } else {
        for name in ["_f_nh", "_k_nh", "_f_dnh", "_k_dnh", "_Ars"] {
            attr::set(c, this, name, empty(c)?)?;
        }
    }
    Ok(Value::None)
}
