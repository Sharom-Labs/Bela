//! Source equation orchestration and auxiliary-speed systems.
use super::*;
pub(super) fn equations(c: &Ctx<'_>, this: &Value, bodies: &Value, loads: &Value) -> Result<Value> {
    let bodies = if none(c, bodies) {
        attr::get(c, this, "bodies")?
    } else {
        bodies.clone()
    };
    let mut loads = if none(c, loads) && !none(c, &attr::get(c, this, "_forcelist")?) {
        attr::get(c, this, "_forcelist")?
    } else {
        loads.clone()
    };
    if raw_ops::equal_objects(c, &loads, &source_list(c, vec![])?)? {
        loads = Value::None;
    }
    if !c.truthy(&attr::get(c, this, "_k_kqdot")?)? {
        return Err(Error::Attribute("Create an instance of KanesMethod with kinematic differential equations to use this method.".into()).into());
    }
    let fr = attr::call(c, this, "_form_fr", vec![loads.clone()])?;
    let frstar = attr::call(c, this, "_form_frstar", vec![bodies.clone()])?;
    let ua = attr::get(c, this, "_uaux")?;
    if c.truthy(&ua)? {
        let mut kw = vec![
            ("u_auxiliary".into(), ua.clone()),
            (
                "constraint_solver".into(),
                attr::get(c, this, "_constraint_solver")?,
            ),
        ];
        if c.truthy(&attr::get(c, this, "_udep")?)? {
            kw.push(("u_dependent".into(), attr::get(c, this, "_udep")?));
            kw.push((
                "velocity_constraints".into(),
                binary(
                    c,
                    Arith::Add,
                    &binary(
                        c,
                        Arith::Mul,
                        &attr::get(c, this, "_k_nh")?,
                        &attr::get(c, this, "u")?,
                    )?,
                    &attr::get(c, this, "_f_nh")?,
                )?,
            ));
            kw.push((
                "acceleration_constraints".into(),
                binary(
                    c,
                    Arith::Add,
                    &binary(
                        c,
                        Arith::Mul,
                        &attr::get(c, this, "_k_dnh")?,
                        &attr::get(c, this, "_udot")?,
                    )?,
                    &attr::get(c, this, "_f_dnh")?,
                )?,
            ));
        }
        let cls = base::global_value(
            c,
            "sympy.physics.mechanics.kane",
            "KanesMethod",
            Value::ClassIdentity(CLASS.identity()),
        )?;
        let km = base::construct(
            c,
            &cls,
            vec![
                attr::get(c, this, "_inertial")?,
                attr::get(c, this, "q")?,
                ua,
            ],
            kw,
        )?;
        attr::set(c, &km, "_qdot_u_map", attr::get(c, this, "_qdot_u_map")?)?;
        attr::set(c, this, "_km", km.clone())?;
        let fraux = attr::call(c, &km, "_form_fr", vec![loads])?;
        let frstaraux = attr::call(c, &km, "_form_frstar", vec![bodies])?;
        attr::set(
            c,
            this,
            "_aux_eq",
            own(c, binary(c, Arith::Add, &fraux, &frstaraux)?)?,
        )?;
        attr::set(
            c,
            this,
            "_fr",
            own(c, attr::call(c, &fr, "col_join", vec![fraux])?)?,
        )?;
        attr::set(
            c,
            this,
            "_frstar",
            own(c, attr::call(c, &frstar, "col_join", vec![frstaraux])?)?,
        )?;
    }
    Ok(Value::Tuple(vec![
        attr::get(c, this, "_fr")?,
        attr::get(c, this, "_frstar")?,
    ]))
}
pub(super) fn eoms(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let result = attr::call(
        c,
        this,
        "kanes_equations",
        vec![
            attr::get(c, this, "bodylist")?,
            attr::get(c, this, "forcelist")?,
        ],
    )?;
    binary(c, Arith::Add, &item(c, &result, 0)?, &item(c, &result, 1)?)
}
pub(super) fn linearize(
    c: &Ctx<'_>,
    this: &Value,
    solver: &Value,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let linearizer = base::construct(
        c,
        &attr::get(c, this, "to_linearizer")?,
        vec![],
        vec![("linear_solver".into(), solver.clone())],
    )?;
    let result = base::construct(c, &attr::get(c, &linearizer, "linearize")?, vec![], kwargs)?;
    binary(
        c,
        Arith::Add,
        &result,
        &Value::Tuple(vec![attr::get(c, &linearizer, "r")?]),
    )
}
