//! Mutable System assembly and source-ordered invalidation.
mod equations;
pub mod metadata;
mod mutate;
mod parse;
mod validate;
use crate::object::{attr, base, set, slot};
use crate::ops::slim_ph6_util::*;
use crate::{Arith, Ctx, Result, Value, raw_ops};
pub use metadata::CLASS;
use bela_core::Error;
fn none(c: &Ctx<'_>, v: &Value) -> bool {
    crate::ops::slim_ph5_body::none(c, v)
}
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    raw_ops::binary(c, op, a, b)
}
fn negative(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    raw_ops::negate(c, v)
}
fn root_builtin(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    let f = base::global_value(c, "builtins", name, Value::Class(name.into()))?;
    base::construct(c, &f, args, vec![])
}
fn tuple(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    root_builtin(c, "tuple", vec![v.clone()])
}
fn slice(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let sliced = slot::get_item(
        c,
        v,
        &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::int(0),
            stop: Value::int(isize::MAX as i64),
            step: Value::int(1),
            original: None,
        })),
    )?;
    // A matrix's flat slice is a source mutable list. Retain its canonical
    // store before the parser appends to it, rather than a raw list snapshot.
    crate::object::copy::adopt_snapshot(c, sliced)
}
fn class(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let module = match name {
        "BodyBase" => "sympy.physics.mechanics.body_base",
        "Joint" => "sympy.physics.mechanics.joint",
        "ActuatorBase" => "sympy.physics.mechanics.actuator",
        _ => "sympy.physics.mechanics",
    };
    base::global_value(
        c,
        module,
        name,
        if name == "Lagrangian" {
            Value::Builtin("Lagrangian")
        } else {
            Value::Class(name.into())
        },
    )
}
fn function_value(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(
        c,
        "sympy.physics.mechanics.functions",
        name,
        Value::Builtin(name),
    )
}
fn immutable(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let f = base::global_value(
        c,
        "sympy",
        "ImmutableMatrix",
        Value::Builtin("_ph6_immutable"),
    )?;
    if !matches!(f, Value::Builtin("_ph6_immutable")) {
        let m = base::construct(
            c,
            &f,
            vec![
                Value::int(1),
                Value::int(slot::len(c, v)? as i64),
                v.clone(),
            ],
            vec![],
        )?;
        return attr::get(c, &m, "T");
    }
    let n = slot::len(c, v)?;
    let data = exprs(c, v)?;
    // The source immutable row's transpose, using the existing matrix transpose.
    let row = bela_core::matrix_data::Matrix::new(1, n, data);
    let column = row.transpose();
    Ok(Value::Expr(bela_core::matrix_node::from_matrix(
        c.core, &column,
    )))
}
fn reset(c: &Ctx<'_>, t: &Value) -> Result<()> {
    attr::set(c, t, "_eom_method", Value::None)
}
fn reset_call(c: &Ctx<'_>, t: &Value, method: &Value, args: &Value, kw: &Value) -> Result<Value> {
    reset(c, t)?;
    let a = source_list(c, vec![t.clone()])?;
    attr::call(c, &a, "extend", vec![args.clone()])?;
    let kwargs = kwargs(c, kw)?;
    base::construct(c, method, crate::context::readers::list(c, &a)?, kwargs)
}
fn kwargs(c: &Ctx<'_>, kw: &Value) -> Result<Vec<(String, Value)>> {
    let items = attr::call(c, kw, "items", vec![])?;
    let it = c.host.iterator(&items)?;
    let mut out = vec![];
    while let Some(p) = c.host.next_object(&it)? {
        out.push((c.string(&item(c, &p, 0)?, "keyword")?, item(c, &p, 1)?));
    }
    Ok(out)
}
fn initialize(c: &Ctx<'_>, t: &Value, frame: &Value, point: &Value) -> Result<Value> {
    let frame_cls = base::global_value(
        c,
        "sympy.physics.vector",
        "ReferenceFrame",
        Value::ClassIdentity(crate::ops::physics_vector_records::frame::CLASS.identity()),
    )?;
    let frame = if none(c, frame) {
        base::construct(c, &frame_cls, vec![Value::str("inertial_frame")], vec![])?
    } else if !c.host.instance_of(frame, &frame_cls)? {
        return Err(Error::Type("Frame must be an instance of ReferenceFrame.".into()).into());
    } else {
        frame.clone()
    };
    attr::set(c, t, "_frame", frame.clone())?;
    let point_cls = base::global_value(
        c,
        "sympy.physics.vector",
        "Point",
        Value::ClassIdentity(crate::ops::point_position108::CLASS.identity()),
    )?;
    let point = if none(c, point) {
        base::construct(c, &point_cls, vec![Value::str("inertial_point")], vec![])?
    } else if !c.host.instance_of(point, &point_cls)? {
        return Err(Error::Type("Fixed point must be an instance of Point.".into()).into());
    } else {
        point.clone()
    };
    attr::set(c, t, "_fixed_point", point.clone())?;
    attr::call(c, &point, "set_vel", vec![frame, Value::int(0)])?;
    for name in [
        "_q_ind",
        "_q_dep",
        "_u_ind",
        "_u_dep",
        "_u_aux",
        "_kdes",
        "_hol_coneqs",
        "_nonhol_coneqs",
    ] {
        attr::set(c, t, name, immutable(c, &source_list(c, vec![])?)?)?;
    }
    attr::set(c, t, "_vel_constrs", Value::None)?;
    for name in ["_bodies", "_joints", "_loads", "_actuators"] {
        attr::set(c, t, name, source_list(c, vec![])?)?;
    }
    reset(c, t)?;
    Ok(Value::None)
}
fn newtonian(c: &Ctx<'_>, cls: &Value, body: &Value) -> Result<Value> {
    if c.host.instance_of(body, &class(c, "Particle")?)? {
        return Err(
            Error::Type("A Particle has no frame so cannot act as the Newtonian.".into()).into(),
        );
    }
    let system = base::construct(
        c,
        cls,
        vec![],
        vec![
            ("frame".into(), attr::get(c, body, "frame")?),
            ("fixed_point".into(), attr::get(c, body, "masscenter")?),
        ],
    )?;
    attr::call(c, &system, "add_bodies", vec![body.clone()])?;
    Ok(system)
}
fn property(c: &Ctx<'_>, t: &Value, name: &str) -> Result<Value> {
    match name {
        "bodies" | "joints" | "loads" | "actuators" => {
            tuple(c, &attr::get(c, t, &format!("_{name}"))?)
        }
        "q" | "u" => attr::call(
            c,
            &attr::get(c, t, &format!("_{name}_ind"))?,
            "col_join",
            vec![attr::get(c, t, &format!("_{name}_dep"))?],
        ),
        "velocity_constraints" => {
            let vel = attr::get(c, t, "_vel_constrs")?;
            if none(c, &vel) {
                let diff = attr::call(
                    c,
                    &attr::get(c, t, "holonomic_constraints")?,
                    "diff",
                    vec![time(c)?],
                )?;
                attr::call(
                    c,
                    &diff,
                    "col_join",
                    vec![attr::get(c, t, "nonholonomic_constraints")?],
                )
            } else {
                Ok(vel)
            }
        }
        _ => unreachable!(),
    }
}
fn is_subclass(c: &Ctx<'_>, a: &Value, name: &str) -> Result<bool> {
    let f = base::global_value(
        c,
        "builtins",
        "issubclass",
        Value::Builtin("_ph6_issubclass"),
    )?;
    let expected = class(c, name)?;
    if matches!(f, Value::Builtin("_ph6_issubclass")) {
        c.host.subclass_of(a, &expected)
    } else {
        c.truthy(&base::construct(c, &f, vec![a.clone(), expected], vec![])?)
    }
}
