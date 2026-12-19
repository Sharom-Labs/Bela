//! Three-dimensional beams over the same owned physics-container graph.
use super::beam_state7::{
    append, data, equal, expression, list, mapping_item, public_data, put, reaction_error,
};
use crate::{
    Args, Ctx, Op, Result, Ty, Value,
    op::{Lit, opt, pos},
    physics_data,
};
use bela_core::{Error, Expr};
#[allow(unused_imports)]
use bela_physics::prelude::*;

fn item(c: &Ctx<'_>, value: &Value, index: usize) -> Result<Value> {
    let value = physics_data::projection(value)?;
    match value {
        Value::List(items) | Value::Tuple(items) => items
            .get(index)
            .cloned()
            .ok_or_else(|| Error::Index("list index out of range".into()).into()),
        value @ Value::Shared(_) => {
            crate::object::slot::get_item(c, &value, &Value::int(index as i64))
        }
        value => c.host.sequence_item(&value, index),
    }
}
fn set_item(c: &Ctx<'_>, value: &Value, index: usize, new: Value) -> Result<()> {
    if let Value::Shared(owner) = value
        && let Some(state) = owner.typed::<physics_data::Container>()
    {
        let Value::List(mut items) = physics_data::read(&state)? else {
            return Err(
                Error::Type("'tuple' object does not support item assignment".into()).into(),
            );
        };
        let slot = items
            .get_mut(index)
            .ok_or_else(|| Error::Index("list assignment index out of range".into()))?;
        *slot = physics_data::own(new)?;
        physics_data::write(&state, Value::List(items))
    } else if matches!(value, Value::Shared(_)) {
        crate::object::slot::set_item(c, value, Value::int(index as i64), new)
    } else {
        c.host.call_method(
            value,
            "__setitem__",
            vec![Value::int(index as i64), new],
            vec![],
        )?;
        Ok(())
    }
}
fn add(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(value) = c.host.binary_operator("+", a, b)? {
        return Ok(value);
    }
    Ok(Value::Expr(
        c.core.add([expression(c, a)?, expression(c, b)?])?,
    ))
}
fn bump(c: &Ctx<'_>, vector: &Value, k: usize, delta: Value) -> Result<()> {
    set_item(c, vector, k, add(c, &item(c, vector, k)?, &delta)?)
}
fn axis(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    Ok(if equal(c, value, &Value::str("x"))? {
        0
    } else if equal(c, value, &Value::str("y"))? {
        1
    } else {
        2
    })
}
fn components(c: &Ctx<'_>, value: &Value) -> Result<[Expr; 3]> {
    Ok([
        expression(c, &item(c, value, 0)?)?,
        expression(c, &item(c, value, 1)?)?,
        expression(c, &item(c, value, 2)?)?,
    ])
}
fn out(values: [Expr; 3]) -> Value {
    Value::List(values.into_iter().map(Value::Expr).collect())
}
fn resolved(c: &Ctx<'_>, object: &Value, name: &str) -> Result<Value> {
    if c.host.overrides(object, name) {
        return c.host.call_method(object, name, vec![], vec![]);
    }
    match name {
        "shear_force" => shear(c, object),
        "bending_moment" => moment(c, object),
        "axial_force" => item(c, &resolved(c, object, "shear_force")?, 0),
        "polar_moment" => polar(c, object),
        "slope" => data(c, object, "_slope"),
        "deflection" => data(c, object, "_deflection"),
        _ => unreachable!(),
    }
}
fn shear(c: &Ctx<'_>, object: &Value) -> Result<Value> {
    let x = expression(c, &public_data(c, object, "variable")?)?;
    let load = components(c, &data(c, object, "_load_vector")?)?;
    Ok(out(c.core.beam3d_shear_force(&load, &x)?))
}
fn moment(c: &Ctx<'_>, object: &Value) -> Result<Value> {
    let x = expression(c, &public_data(c, object, "variable")?)?;
    let moments = components(c, &data(c, object, "_moment_load_vector")?)?;
    let shear = components(c, &resolved(c, object, "shear_force")?)?;
    Ok(out(c.core.beam3d_bending_moment(&moments, &shear, &x)?))
}
fn polar(c: &Ctx<'_>, object: &Value) -> Result<Value> {
    let second = public_data(c, object, "second_moment")?;
    let projected = crate::object::argument::adapt(c, physics_data::projection(&second)?)?;
    if matches!(projected, Value::List(_) | Value::Tuple(_)) || c.host.iterable(&projected)? {
        let mut result = Value::int(0);
        let iterator = c.host.iterator(&projected)?;
        while let Some(value) = c.host.next_item(&iterator)? {
            result = add(c, &result, &value)?;
        }
        Ok(result)
    } else if let Some(value) = c.host.binary_operator("*", &Value::int(2), &second)? {
        Ok(value)
    } else {
        Ok(Value::Expr(
            c.core.mul([c.core.integer(2), expression(c, &second)?])?,
        ))
    }
}
fn map_set(c: &Ctx<'_>, map: &Value, key: Value, value: Value) -> Result<()> {
    if let Value::Shared(owner) = map
        && let Some(state) = owner.typed::<physics_data::Container>()
    {
        let Value::Dict(mut items) = physics_data::read(&state)? else {
            return Err(Error::Type("expected mapping".into()).into());
        };
        let mut found = None;
        for (i, (old, _)) in items.iter().enumerate() {
            if equal(c, old, &key)? {
                found = Some(i);
                break;
            }
        }
        let value = physics_data::own(value)?;
        if let Some(i) = found {
            items[i].1 = value;
        } else {
            items.push((key, value));
        }
        physics_data::write(&state, Value::Dict(items))
    } else if matches!(map, Value::Shared(_)) {
        crate::object::slot::set_item(c, map, key, value)
    } else {
        c.host
            .call_method(map, "__setitem__", vec![key, value], vec![])?;
        Ok(())
    }
}
fn map_find(c: &Ctx<'_>, map: &Value, key: &Value) -> Result<Option<Value>> {
    if let Value::Dict(items) = physics_data::projection(map)? {
        for (k, v) in items {
            if equal(c, &k, key)? {
                return Ok(Some(v));
            }
        }
        Ok(None)
    } else if matches!(map, Value::Shared(_)) {
        if crate::object::slot::contains(c, map, key)? {
            crate::object::slot::get_item(c, map, key).map(Some)
        } else {
            Ok(None)
        }
    } else if c.truthy(
        &c.host
            .call_method(map, "__contains__", vec![key.clone()], vec![])?,
    )? {
        c.host
            .call_method(map, "__getitem__", vec![key.clone()], vec![])
            .map(Some)
    } else {
        Ok(None)
    }
}
fn apply_load(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let x = expression(c, &public_data(c, &object, "variable")?)?;
    let value = a.expr(c, 1)?;
    let start = a.expr(c, 2)?;
    let order = a.expr(c, 3)?;
    let k = axis(c, &a.value(4))?;
    let moment = a.op.name == "Beam3D.apply_moment_load";
    if order != c.core.integer(if moment { -2 } else { -1 }) {
        bump(
            c,
            &data(
                c,
                &object,
                if moment {
                    "_moment_load_vector"
                } else {
                    "_load_vector"
                },
            )?,
            k,
            Value::Expr(value.clone()),
        )?;
    } else if moment && k == 0 {
        let torsion = data(c, &object, "_torsion_moment")?;
        let start = Value::Expr(start.clone());
        let value = match map_find(c, &torsion, &start)? {
            Some(old) => add(c, &old, &Value::Expr(value.clone()))?,
            None => Value::Expr(value.clone()),
        };
        map_set(c, &torsion, start, value)?;
    }
    let sf = c
        .core
        .func(bela_core::Func::SingularityFunction, &[x, start, order])?;
    bump(
        c,
        &data(c, &object, "_load_Singularity")?,
        if moment { 0 } else { k },
        Value::Expr(c.core.mul([value, sf])?),
    )?;
    Ok(Value::None)
}
fn support(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let loc = a.value(1);
    let kind = a.value(2);
    let name = c.host.to_str(&loc)?;
    let force = Value::Expr(c.core.symbol(&format!("R_{name}")));
    let pinned = equal(c, &kind, &Value::str("pin"))? || equal(c, &kind, &Value::str("roller"))?;
    let reactions = data(c, &object, "_reaction_loads")?;
    let boundary = data(c, &object, "_boundary_conditions")?;
    let values = if pinned {
        force.clone()
    } else {
        Value::List(vec![
            force.clone(),
            Value::Expr(c.core.symbol(&format!("M_{name}"))),
        ])
    };
    map_set(c, &reactions, force, values)?;
    let zeros = || Value::List(vec![Value::int(0); 3]);
    append(
        c,
        &mapping_item(c, &boundary, "deflection")?,
        Value::Tuple(vec![loc.clone(), zeros()]),
    )?;
    if !pinned {
        append(
            c,
            &mapping_item(c, &boundary, "slope")?,
            Value::Tuple(vec![loc, zeros()]),
        )?;
    }
    Ok(Value::None)
}
fn reactions(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let x = expression(c, &public_data(c, &object, "variable")?)?;
    let length = expression(c, &public_data(c, &object, "length")?)?;
    let loads = components(c, &data(c, &object, "_load_Singularity")?)?;
    let unknowns = a
        .varargs
        .iter()
        .map(|v| expression(c, v))
        .collect::<Result<Vec<_>>>()?;
    for direction in c
        .core
        .beam3d_solve_reactions(&loads, &x, &length, &unknowns)
    {
        let Some((keys, values)) = direction.map_err(reaction_error)? else {
            continue;
        };
        let stored = data(c, &object, "_reaction_loads")?;
        for (key, value) in keys.iter().zip(&values) {
            let key = Value::Expr(key.clone());
            if let Some(old) = map_find(c, &stored, &key)?
                && !equal(c, &Value::Expr(value.clone()), &old)?
            {
                return Err(Error::InvalidArgument(format!(
                    "Ambiguous solution for {} in different directions.",
                    c.host.to_str(&key)?
                ))
                .into());
            }
        }
        for (key, value) in keys.into_iter().zip(values) {
            map_set(c, &stored, Value::Expr(key), Value::Expr(value))?;
        }
    }
    Ok(Value::None)
}
fn torsion(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let x = expression(c, &public_data(c, &object, "variable")?)?;
    let mapping = data(c, &object, "_torsion_moment")?;
    let moments = if let Value::Dict(pairs) = physics_data::projection(&mapping)? {
        pairs
            .into_iter()
            .map(|(k, v)| Ok((expression(c, &k)?, expression(c, &v)?)))
            .collect::<Result<Vec<_>>>()?
    } else {
        let iterator = c.host.iterator(&mapping)?;
        let mut pairs = vec![];
        while let Some(key) = c.host.next_item(&iterator)? {
            let value = c
                .host
                .call_method(&mapping, "__getitem__", vec![key.clone()], vec![])?;
            pairs.push((expression(c, &key)?, expression(c, &value)?));
        }
        pairs
    };
    let modulus = public_data(c, &object, "shear_modulus")?;
    let polar = resolved(c, &object, "polar_moment")?;
    let stiffness = if let Some(value) = c.host.binary_operator("*", &modulus, &polar)? {
        expression(c, &value)?
    } else {
        c.core
            .mul([expression(c, &modulus)?, expression(c, &polar)?])?
    };
    let result = c.core.beam3d_angular_deflection(&x, &moments, &stiffness)?;
    put(c, &object, "_angular_deflection", Value::Expr(result))?;
    Ok(Value::None)
}
fn beam3d_dsolve_rhs(
    cx: &bela_core::Context,
    eq: &Expr,
    f: Option<&Expr>,
) -> bela_core::Result<Expr> {
    use bela_ode::ode::dsolve::DsolveOut;
    use bela_ode::ode::dsolve::OdeOpts;
    use bela_ode::ode::dsolve::dsolve;
    let e = cx.relational(bela_core::Compound::Equality, eq, &cx.zero())?;
    let opts = OdeOpts {
        hint: "default".into(),
        ics: vec![],
        xi: None,
        eta: None,
        x0: Some(cx.zero()),
        n: Some(6),
    };
    match dsolve(cx, &e, f, true, &opts)? {
        DsolveOut::Sols(s) if s.len() == 1 => bela_core::order::sympy_args(&s[0])
            .get(1)
            .cloned()
            .ok_or_else(|| Error::Index("tuple index out of range".into())),
        _ => Err(Error::Attribute(
            "'list' object has no attribute 'args'".into(),
        )),
    }
}

fn slope_deflection(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let second = public_data(c, &object, "second_moment")?;
    let (iy, iz) = if matches!(physics_data::projection(&second)?, Value::List(_))
        || c.host
            .instance_of(&second, &Value::Class("builtins.list".into()))?
    {
        (
            expression(c, &item(c, &second, 0)?)?,
            expression(c, &item(c, &second, 1)?)?,
        )
    } else {
        let i = expression(c, &second)?;
        (i.clone(), i)
    };
    let input = bela_physics::continuum::beam3d::Beam3dSlopeInput {
        x: expression(c, &public_data(c, &object, "variable")?)?,
        length: expression(c, &public_data(c, &object, "length")?)?,
        elastic_modulus: expression(c, &public_data(c, &object, "elastic_modulus")?)?,
        shear_modulus: expression(c, &public_data(c, &object, "shear_modulus")?)?,
        iy,
        iz,
        area: expression(c, &data(c, &object, "_area")?)?,
        load: components(c, &data(c, &object, "_load_vector")?)?,
        moment: components(c, &data(c, &object, "_moment_load_vector")?)?,
    };
    let (curves, error) = c.core.beam3d_slope_deflection(&input, beam3d_dsolve_rhs);
    let deflection = data(c, &object, "_deflection")?;
    let slope = data(c, &object, "_slope")?;
    for (is_deflection, k, value) in curves {
        set_item(
            c,
            if is_deflection { &deflection } else { &slope },
            k,
            Value::Expr(value),
        )?;
    }
    if let Some(error) = error {
        return Err(reaction_error(error));
    }
    Ok(Value::None)
}
fn query(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    Ok(match a.op.short_name() {
        "polar_moment" => polar(c, &object)?,
        "shear_force" => shear(c, &object)?,
        "axial_force" => item(c, &resolved(c, &object, "shear_force")?, 0)?,
        "bending_moment" => moment(c, &object)?,
        "torsional_moment" => item(c, &resolved(c, &object, "bending_moment")?, 0)?,
        "slope" => data(c, &object, "_slope")?,
        "deflection" => data(c, &object, "_deflection")?,
        "angular_deflection" => data(c, &object, "_angular_deflection")?,
        "axial_stress" => {
            let force = resolved(c, &object, "axial_force")?;
            let area = data(c, &object, "_area")?;
            if let Some(value) = c.host.binary_operator("/", &force, &area)? {
                value
            } else {
                Value::Expr(
                    c.core
                        .div(&expression(c, &force)?, &expression(c, &area)?)?,
                )
            }
        }
        "shear_stress" => {
            let forces = list(c, &resolved(c, &object, "shear_force")?)?;
            let mut values = vec![];
            for force in forces {
                let area = data(c, &object, "_area")?;
                values.push(
                    if let Some(value) = c.host.binary_operator("/", &force, &area)? {
                        value
                    } else {
                        Value::Expr(
                            c.core
                                .div(&expression(c, &force)?, &expression(c, &area)?)?,
                        )
                    },
                );
            }
            Value::List(values)
        }
        _ => unreachable!(),
    })
}
fn maximum(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let name = a.op.short_name();
    let (method, derivative) = if name.contains("shear") {
        ("shear_force", "load_vector")
    } else if name.contains("deflection") {
        ("deflection", "slope")
    } else {
        ("bending_moment", "shear_force")
    };
    let k = axis(
        c,
        &Value::str(&c.string(&a.value(1), "dir")?.to_lowercase()),
    )?;
    let curve = item(c, &resolved(c, &object, method)?, k)?;
    let derivative = item(
        c,
        &if derivative == "load_vector" {
            public_data(c, &object, derivative)?
        } else {
            resolved(c, &object, derivative)?
        },
        k,
    )?;
    let end = if method == "deflection" {
        data(c, &object, "_length")?
    } else {
        public_data(c, &object, "length")?
    };
    if !c.truthy(&curve)? {
        return Ok(Value::Tuple(vec![Value::int(0), Value::int(0)]));
    }
    let x = expression(c, &public_data(c, &object, "variable")?)?;
    let length = expression(c, &public_data(c, &object, "length")?)?;
    let curve = expression(c, &curve)?;
    let derivative = expression(c, &derivative)?;
    let end_expr = expression(c, &end)?;
    let (i, zeros, value) = crate::call_hooks::with_units(c, || {
        c.core
            .beam3d_max(&curve, &derivative, &x, &length, &end_expr)
    })?;
    let at = if i < zeros.len() {
        Value::Expr(zeros[i].clone())
    } else if i == zeros.len() {
        Value::int(0)
    } else {
        end
    };
    Ok(Value::Tuple(vec![at, Value::Expr(value)]))
}
fn all_maxima(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let (name, op) = match a.op.short_name() {
        "max_shear_force" => ("_max_shear_force", &MAX_SHEAR_AXIS),
        "max_deflection" => ("_max_deflection", &MAX_DEFLECTION_AXIS),
        _ => ("_max_bending_moment", &MAX_MOMENT_AXIS),
    };
    let mut results = vec![];
    for axis in ["x", "y", "z"] {
        results.push(if c.host.overrides(&object, name) {
            c.host
                .call_method(&object, name, vec![Value::str(axis)], vec![])?
        } else {
            let args = crate::bind(
                op,
                vec![object.clone(), Value::str(axis)],
                Vec::<(String, Value)>::new(),
            )?;
            maximum(c, &args)?
        });
    }
    Ok(Value::List(results))
}
macro_rules! method {
    ($id:ident,$name:literal,$params:expr,$kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("Beam3D.", $name),
            concat!("sympy.physics.continuum_mechanics.beam.Beam3D.", $name),
            "Beam3D",
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
macro_rules! unary {
    ($id:ident,$name:literal,$kernel:expr) => {
        method!($id, $name, &[pos("self", Ty::Any)], $kernel);
    };
}
unary!(POLAR, "polar_moment", query);
unary!(SHEAR, "shear_force", query);
unary!(AXIAL, "axial_force", query);
unary!(SHEAR_STRESS, "shear_stress", query);
unary!(AXIAL_STRESS, "axial_stress", query);
unary!(MOMENT, "bending_moment", query);
unary!(TORSIONAL, "torsional_moment", query);
unary!(SLOPE, "slope", query);
unary!(DEFLECTION, "deflection", query);
unary!(ANGULAR, "angular_deflection", query);
unary!(TORSION_SOLVE, "solve_for_torsion", torsion);
unary!(SLOPE_SOLVE, "solve_slope_deflection", slope_deflection);
unary!(MAX_SHEAR, "max_shear_force", all_maxima);
unary!(MAX_MOMENT, "max_bending_moment", all_maxima);
unary!(MAX_BMOMENT, "max_bmoment", all_maxima);
unary!(MAX_DEFLECTION, "max_deflection", all_maxima);
method!(
    LOAD,
    "apply_load",
    &[
        pos("self", Ty::Any),
        pos("value", Ty::Expr),
        pos("start", Ty::Expr),
        pos("order", Ty::Expr),
        opt("dir", Ty::Any, Lit::Str("y"))
    ],
    apply_load
);
method!(
    MOMENT_LOAD,
    "apply_moment_load",
    &[
        pos("self", Ty::Any),
        pos("value", Ty::Expr),
        pos("start", Ty::Expr),
        pos("order", Ty::Expr),
        opt("dir", Ty::Any, Lit::Str("y"))
    ],
    apply_load
);
method!(
    SUPPORT,
    "apply_support",
    &[
        pos("self", Ty::Any),
        pos("loc", Ty::Any),
        opt("type", Ty::Any, Lit::Str("fixed"))
    ],
    support
);
method!(
    REACTIONS,
    "solve_for_reaction_loads",
    &[
        pos("self", Ty::Any),
        crate::op::varargs("reaction", Ty::Any)
    ],
    reactions
);
method!(
    MAX_SHEAR_AXIS,
    "_max_shear_force",
    &[pos("self", Ty::Any), pos("dir", Ty::Any)],
    maximum
);
method!(
    MAX_MOMENT_AXIS,
    "_max_bending_moment",
    &[pos("self", Ty::Any), pos("dir", Ty::Any)],
    maximum
);
method!(
    MAX_DEFLECTION_AXIS,
    "_max_deflection",
    &[pos("self", Ty::Any), pos("dir", Ty::Any)],
    maximum
);
