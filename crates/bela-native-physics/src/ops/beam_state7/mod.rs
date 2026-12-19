//! Beam methods over the owned scalar and nested-container state.
use crate::{
    Args, Ctx, Op, Result, Ty, Value,
    op::{Lit, opt, pos},
    physics_data, record,
};
use bela_core::{Error, Expr, Func};
use bela_physics::continuum::beam::BeamCurveInput;
#[allow(unused_imports)]
use bela_physics::prelude::*;

pub fn data(c: &Ctx<'_>, object: &Value, name: &str) -> Result<Value> {
    if let Value::Shared(owner) = object
        && owner.typed::<record::Record>().is_some()
    {
        record::get(&super::beam::state(c, object)?, name)
    } else if crate::object::instance::of(object).is_some() {
        crate::object::attr::get(c, object, name)
    } else {
        c.host.borrow_attr(object, name)
    }
}
pub fn put(c: &Ctx<'_>, object: &Value, name: &str, value: Value) -> Result<()> {
    if let Value::Shared(owner) = object
        && owner.typed::<record::Record>().is_some()
    {
        record::set(&super::beam::state(c, object)?, name.into(), value)
    } else {
        let value = if crate::object::instance::of(object).is_some() {
            crate::object::copy::adopt_snapshot(c, value)?
        } else {
            value
        };
        crate::object::attr::set(c, object, name, value)
    }
}
pub fn list(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let value = crate::object::argument::adapt(c, physics_data::projection(value)?)?;
    crate::context::readers::list(c, &value)
}
fn iterator(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let value = physics_data::projection(value)?;
    if matches!(value, Value::Shared(_)) {
        crate::object::iter::of(c, &value)
    } else {
        c.host.iterator(&value)
    }
}
pub fn expression(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    Ok(c.core
        .import(&c.sympify_expr(&physics_data::projection(value)?)?)?)
}
pub fn append(c: &Ctx<'_>, target: &Value, value: Value) -> Result<()> {
    if let Value::Shared(object) = target
        && let Some(state) = object.typed::<physics_data::Container>()
    {
        let Value::List(mut items) = physics_data::read(&state)? else {
            return Err(Error::Type("expected list".into()).into());
        };
        items.push(physics_data::own(value)?);
        physics_data::write(&state, Value::List(items))
    } else if crate::object::list::of(target).is_some() {
        crate::object::attr::call(c, target, "append", vec![value])?;
        Ok(())
    } else {
        c.host.call_method(target, "append", vec![value], vec![])?;
        Ok(())
    }
}
pub fn equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    c.host
        .eq(&physics_data::projection(a)?, &physics_data::projection(b)?)
}
fn contains(c: &Ctx<'_>, target: &Value, key: &Value) -> Result<bool> {
    if crate::object::list::of(target).is_some() {
        crate::object::slot::contains(c, target, key)
    } else if matches!(target, Value::Shared(_)) {
        for value in list(c, target)? {
            if equal(c, &value, key)? {
                return Ok(true);
            }
        }
        Ok(false)
    } else {
        c.truthy(
            &c.host
                .call_method(target, "__contains__", vec![key.clone()], vec![])?,
        )
    }
}
fn remove(c: &Ctx<'_>, target: &Value, key: &Value) -> Result<()> {
    if let Value::Shared(object) = target
        && let Some(state) = object.typed::<physics_data::Container>()
    {
        let mut items = list(c, target)?;
        let mut found = None;
        for (i, value) in items.iter().enumerate() {
            if equal(c, value, key)? {
                found = Some(i);
                break;
            }
        }
        let index =
            found.ok_or_else(|| Error::InvalidArgument("list.remove(x): x not in list".into()))?;
        items.remove(index);
        physics_data::write(&state, Value::List(items))
    } else if crate::object::list::of(target).is_some() {
        crate::object::attr::call(c, target, "remove", vec![key.clone()])?;
        Ok(())
    } else {
        c.host
            .call_method(target, "remove", vec![key.clone()], vec![])?;
        Ok(())
    }
}
fn add_load(c: &Ctx<'_>, object: &Value, delta: Expr) -> Result<()> {
    for name in ["_load", "_original_load"] {
        let current = data(c, object, name)?;
        let delta = Value::Expr(delta.clone());
        let value = if let Some(value) = c.host.binary_operator("+", &current, &delta)? {
            value
        } else {
            Value::Expr(
                c.core
                    .add([expression(c, &current)?, expression(c, &delta)?])?,
            )
        };
        put(c, object, name, value)?;
    }
    Ok(())
}
fn load(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let x = super::beam::field(c, &object, "variable")?;
    let value = a.expr(c, 1)?;
    let start = a.expr(c, 2)?;
    let order = a.expr(c, 3)?;
    let end = a.value(4);
    let key = Value::Tuple(vec![
        Value::Expr(value.clone()),
        Value::Expr(start.clone()),
        Value::Expr(order.clone()),
        end.clone(),
    ]);
    let history = data(c, &object, "_applied_loads")?;
    let term = c.core.beam_load_term(&x, &value, &start, &order)?;
    let deleting = a.op.name == "Beam.remove_load";
    if deleting {
        if !contains(c, &history, &key)? {
            return Err(Error::InvalidArgument(
                "No such load distribution exists on the beam object.".into(),
            )
            .into());
        }
        add_load(c, &object, c.core.neg(&term)?)?;
        remove(c, &history, &key)?;
    } else {
        append(c, &history, key)?;
        add_load(c, &object, term)?;
    }
    if !matches!(end, Value::None) {
        let end = expression(c, &end)?;
        for term in c
            .core
            .beam_load_end_terms(&x, &value, &start, &order, &end, deleting)?
        {
            add_load(c, &object, term)?;
        }
    }
    Ok(Value::None)
}
fn bcs(c: &Ctx<'_>, object: &Value, name: &str) -> Result<Vec<(Expr, Expr)>> {
    let mapping = data(c, object, "_boundary_conditions")?;
    let mapping = physics_data::projection(&mapping)?;
    let value = if let Value::Dict(items) = &mapping {
        let mut found = None;
        for (key, value) in items {
            if c.host.eq(key, &Value::str(name))? {
                found = Some(value.clone());
                break;
            }
        }
        found.ok_or_else(|| crate::NativeError::Key {
            key: Value::str(name),
            message: format!("'{name}'"),
        })?
    } else if matches!(mapping, Value::Shared(_)) {
        crate::object::slot::get_item(c, &mapping, &Value::str(name))?
    } else {
        c.host
            .call_method(&mapping, "__getitem__", vec![Value::str(name)], vec![])?
    };
    let value = physics_data::projection(&value)?;
    let iterator = iterator(c, &value)?;
    let mut result = Vec::new();
    while let Some(pair) = c.host.next_item(&iterator)? {
        let pair = physics_data::projection(&pair)?;
        let item = |index| match &pair {
            Value::Tuple(items) => items
                .get(index)
                .cloned()
                .ok_or_else(|| Error::Index("tuple index out of range".into()).into()),
            Value::List(items) => items
                .get(index)
                .cloned()
                .ok_or_else(|| Error::Index("list index out of range".into()).into()),
            Value::Shared(_) => crate::object::slot::get_item(c, &pair, &Value::int(index as i64)),
            _ => c.host.sequence_item(&pair, index),
        };
        let first = item(0)?;
        let second = item(1)?;
        result.push((expression(c, &first)?, expression(c, &second)?));
    }
    Ok(result)
}
pub fn public_data(c: &Ctx<'_>, object: &Value, name: &str) -> Result<Value> {
    if let Value::Shared(owner) = object
        && owner.typed::<record::Record>().is_some()
    {
        data(c, object, &format!("_{name}"))
    } else if crate::object::instance::of(object).is_some() {
        crate::object::attr::get(c, object, name)
    } else {
        c.host.borrow_attr(object, name)
    }
}
enum CurveCase {
    Slope,
    Deflection { no_defl: bool, no_slope: bool },
}
fn boundary_has(c: &Ctx<'_>, object: &Value, name: &str) -> Result<bool> {
    c.truthy(&physics_data::projection(&mapping_item(
        c,
        &data(c, object, "_boundary_conditions")?,
        name,
    )?)?)
}
fn curve_input_fields(
    c: &Ctx<'_>,
    object: &Value,
    fields: (&Value, &Value, &Value),
    case: CurveCase,
) -> Result<BeamCurveInput> {
    let (x, elastic_modulus, second_moment) = fields;
    let x = expression(c, x)?;
    let (skip_joined, needs_base, mut needs_flexibility) = match case {
        CurveCase::Slope => (false, false, true),
        CurveCase::Deflection { no_defl, no_slope } => {
            (no_defl && !no_slope, no_defl || no_slope, no_slope)
        }
    };
    let basic = if skip_joined {
        None
    } else {
        c.host
            .basic_expr(second_moment)?
            .map(|e| c.core.import(&e))
            .transpose()?
    };
    let joined = if basic
        .as_ref()
        .is_some_and(|e| matches!(e.node(), bela_core::Node::Func(Func::Piecewise, _)))
        && c.truthy(&data(c, object, "_joined_beam")?)?
    {
        Some(
            basic
                .as_ref()
                .expect("Piecewise")
                .args()
                .iter()
                .map(|pair| {
                    let a = pair.args();
                    let condition = a
                        .get(1)
                        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
                    let end = condition
                        .args()
                        .get(1)
                        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
                    Ok((a[0].clone(), end.clone()))
                })
                .collect::<Result<_>>()?,
        )
    } else {
        None
    };
    needs_flexibility |= joined.is_some();
    let base = if needs_base && joined.is_none() {
        c.string(&data(c, object, "_base_char")?, "base_char")?
    } else {
        "C".into()
    };
    // These coefficients are never read in the selected scalar slope-input
    // branch. Do not sympify unused runtime values or invoke their callbacks.
    let elastic_modulus = if needs_flexibility {
        expression(c, elastic_modulus)?
    } else {
        c.core.one()
    };
    let second_moment = if needs_flexibility {
        expression(c, second_moment)?
    } else {
        c.core.one()
    };
    Ok(BeamCurveInput {
        x,
        elastic_modulus,
        second_moment,
        moment: None,
        slope: None,
        joined,
        bc_slope: vec![],
        bc_deflection: vec![],
        base,
    })
}
fn resolved(c: &Ctx<'_>, object: &Value, name: &str) -> Result<Expr> {
    if c.host.overrides(object, name) {
        expression(c, &c.host.call_method(object, name, vec![], vec![])?)
    } else {
        match name {
            "slope" => slope(c, object),
            "deflection" => deflection(c, object),
            "bending_moment" => super::beam::resolved_moment(c, object),
            _ => unreachable!(),
        }
    }
}
fn slope(c: &Ctx<'_>, object: &Value) -> Result<Expr> {
    let x = public_data(c, object, "variable")?;
    let elastic_modulus = public_data(c, object, "elastic_modulus")?;
    let second_moment = public_data(c, object, "second_moment")?;
    if !boundary_has(c, object, "slope")? {
        c.core
            .beam_slope_from(&resolved(c, object, "deflection")?, &expression(c, &x)?)
            .map_err(Into::into)
    } else {
        let mut input = curve_input_fields(
            c,
            object,
            (&x, &elastic_modulus, &second_moment),
            CurveCase::Slope,
        )?;
        input.moment = Some(resolved(c, object, "bending_moment")?);
        if input.joined.is_none() {
            input.bc_slope = bcs(c, object, "slope")?;
        }
        c.core.beam_slope(&input).map_err(Into::into)
    }
}
fn deflection(c: &Ctx<'_>, object: &Value) -> Result<Expr> {
    let x = public_data(c, object, "variable")?;
    let elastic_modulus = public_data(c, object, "elastic_modulus")?;
    let second_moment = public_data(c, object, "second_moment")?;
    let no_slope = !boundary_has(c, object, "slope")?;
    let no_defl = !boundary_has(c, object, "deflection")?;
    let mut input = curve_input_fields(
        c,
        object,
        (&x, &elastic_modulus, &second_moment),
        CurveCase::Deflection { no_defl, no_slope },
    )?;
    let joined = input.joined.is_some();
    if !no_slope && (no_defl || !joined) {
        input.slope = Some(resolved(c, object, "slope")?);
    }
    if no_slope || joined {
        input.moment = Some(resolved(c, object, "bending_moment")?);
    }
    if !no_defl && !joined {
        input.bc_deflection = bcs(c, object, "deflection")?;
    }
    c.core
        .beam_deflection_case(&input, no_defl, no_slope)
        .map_err(Into::into)
}
macro_rules! curve {
    ($id:ident,$name:literal,$kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("Beam.", $name),
            concat!("sympy.physics.continuum_mechanics.beam.Beam.", $name),
            "Beam",
            &[pos("self", Ty::Any)],
            Ty::Any,
            $kernel,
        );
    };
}
curve!(SLOPE, "slope", |c, a| slope(c, &a.value(0))
    .map(Value::Expr));
curve!(DEFLECTION, "deflection", |c, a| deflection(c, &a.value(0))
    .map(Value::Expr));
curve!(MAX_DEFLECTION, "max_deflection", |c, a| {
    let object = a.value(0);
    let x = super::beam::field(c, &object, "variable")?;
    let points = c.core.beam_slope_zeros(
        &resolved(c, &object, "slope")?,
        &x,
        &super::beam::field(c, &object, "length")?,
    )?;
    Ok(
        match c
            .core
            .beam_max_deflection(&points, &resolved(c, &object, "deflection")?, &x)?
        {
            Some((at, value)) => Value::Tuple(vec![Value::Expr(at), Value::Expr(value)]),
            None => Value::None,
        },
    )
});
macro_rules! load_op {
    ($id:ident,$name:literal) => {
        pub static $id: Op = Op::method(
            concat!("Beam.", $name),
            concat!("sympy.physics.continuum_mechanics.beam.Beam.", $name),
            "Beam",
            &[
                pos("self", Ty::Any),
                pos("value", Ty::Any),
                pos("start", Ty::Any),
                pos("order", Ty::Any),
                opt("end", Ty::Any, Lit::None),
            ],
            Ty::Any,
            load,
        )
        .borrow_objects();
    };
}
load_op!(APPLY_LOAD, "apply_load");
load_op!(REMOVE_LOAD, "remove_load");

pub fn mapping_item(c: &Ctx<'_>, mapping: &Value, name: &str) -> Result<Value> {
    match physics_data::projection(mapping)? {
        Value::Dict(items) => {
            for (key, value) in items {
                if c.host.eq(&key, &Value::str(name))? {
                    return Ok(value);
                }
            }
            Err(crate::NativeError::Key {
                key: Value::str(name),
                message: format!("'{name}'"),
            })
        }
        value @ Value::Shared(_) => crate::object::slot::get_item(c, &value, &Value::str(name)),
        value => c.host.call_object(
            &c.host.get_method(&value, "__getitem__")?,
            vec![Value::str(name)],
        ),
    }
}
fn apply(c: &Ctx<'_>, object: &Value, value: Value, loc: Value, order: i64) -> Result<()> {
    let args = vec![
        object.clone(),
        value.clone(),
        loc.clone(),
        Value::int(order),
    ];
    if c.host.overrides(object, "apply_load") {
        c.host.call_method(
            object,
            "apply_load",
            args.into_iter().skip(1).collect(),
            vec![],
        )?;
    } else {
        let args = crate::bind(&APPLY_LOAD, args, Vec::<(String, Value)>::new())?;
        (APPLY_LOAD.kernel)(c, &args)?;
    }
    Ok(())
}
fn support(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let loc = c.host.sympify(c.core, &a.value(1))?;
    let kind = a.value(2);
    append(
        c,
        &data(c, &object, "_applied_supports")?,
        Value::Tuple(vec![loc.clone(), kind.clone()]),
    )?;
    let pin = c.host.eq(&kind, &Value::str("pin"))? || c.host.eq(&kind, &Value::str("roller"))?;
    let name = c.host.to_str(&loc)?;
    let force = Value::Expr(c.core.symbol(&format!("R_{name}")));
    let bc = data(c, &object, "_boundary_conditions")?;
    let history = data(c, &object, "_support_as_loads")?;
    let row = |value: Value, order| {
        Value::Tuple(vec![value, loc.clone(), Value::int(order), Value::None])
    };
    if pin {
        apply(c, &object, force.clone(), loc.clone(), -1)?;
        append(
            c,
            &mapping_item(c, &bc, "deflection")?,
            Value::Tuple(vec![loc.clone(), Value::int(0)]),
        )?;
        append(c, &history, row(force.clone(), -1))?;
        Ok(force)
    } else {
        let moment = Value::Expr(c.core.symbol(&format!("M_{name}")));
        apply(c, &object, force.clone(), loc.clone(), -1)?;
        apply(c, &object, moment.clone(), loc.clone(), -2)?;
        append(
            c,
            &mapping_item(c, &bc, "deflection")?,
            Value::Tuple(vec![loc.clone(), Value::int(0)]),
        )?;
        append(
            c,
            &mapping_item(c, &bc, "slope")?,
            Value::Tuple(vec![loc.clone(), Value::int(0)]),
        )?;
        append(c, &history, row(moment.clone(), -2))?;
        append(c, &history, row(force.clone(), -1))?;
        Ok(Value::Tuple(vec![force, moment]))
    }
}
fn get_i(c: &Ctx<'_>, object: &Value, loc: &Value) -> Result<Value> {
    let value = if matches!(object, Value::Shared(_)) {
        data(c, object, "_second_moment")?
    } else {
        c.host.borrow_attr(object, "second_moment")?
    };
    let Some(expr) = c.host.basic_expr(&value)? else {
        return Ok(value);
    };
    let expr = c.core.import(&expr)?;
    if !matches!(expr.node(), bela_core::Node::Func(Func::Piecewise, _)) {
        return Ok(value);
    }
    for pair in expr.args() {
        let args = pair.args();
        let condition = args
            .get(1)
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        let end = condition
            .args()
            .get(1)
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        let comparison =
            c.core
                .relational(bela_core::Compound::LessThan, &expression(c, loc)?, end)?;
        if c.truthy(&Value::Expr(comparison))? {
            return Ok(Value::Expr(args[0].clone()));
        }
    }
    Ok(Value::None)
}
fn hinge(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let loc = c.host.sympify(c.core, &a.value(1))?;
    let e = if matches!(object, Value::Shared(_)) {
        data(c, &object, "_elastic_modulus")?
    } else {
        c.host.borrow_attr(&object, "elastic_modulus")?
    };
    let i = if c.host.overrides(&object, "_get_I") {
        c.host
            .call_method(&object, "_get_I", vec![loc.clone()], vec![])?
    } else {
        get_i(c, &object, &loc)?
    };
    let rotation = a.op.name == "Beam.apply_rotation_hinge";
    let (prefix, applied, symbols, order, boundary) = if rotation {
        (
            "P",
            "_applied_rotation_hinges",
            "_rotation_hinge_symbols",
            -3,
            "bending_moment",
        )
    } else {
        (
            "W",
            "_applied_sliding_hinges",
            "_sliding_hinge_symbols",
            -4,
            "shear_force",
        )
    };
    let jump = Value::Expr(c.core.symbol(&format!("{prefix}_{}", c.host.to_str(&loc)?)));
    append(c, &data(c, &object, applied)?, loc.clone())?;
    append(c, &data(c, &object, symbols)?, jump.clone())?;
    let mul = |left: &Value, right: &Value| -> Result<Value> {
        Ok(
            if let Some(value) = c.host.binary_operator("*", left, right)? {
                value
            } else if matches!(left, Value::None) || matches!(right, Value::None) {
                return Err(Error::Type(format!(
                    "unsupported operand type(s) for *: '{}' and '{}'",
                    c.host.type_name(left),
                    c.host.type_name(right)
                ))
                .into());
            } else {
                Value::Expr(c.core.mul([expression(c, left)?, expression(c, right)?])?)
            },
        )
    };
    apply(c, &object, mul(&mul(&e, &i)?, &jump)?, loc.clone(), order)?;
    let bc = data(c, &object, "_boundary_conditions")?;
    append(
        c,
        &mapping_item(c, &bc, boundary)?,
        Value::Tuple(vec![loc, Value::int(0)]),
    )?;
    Ok(jump)
}
pub static SUPPORT: Op = Op::method(
    "Beam.apply_support",
    "sympy.physics.continuum_mechanics.beam.Beam.apply_support",
    "Beam",
    &[
        pos("self", Ty::Any),
        pos("loc", Ty::Any),
        opt("type", Ty::Any, Lit::Str("fixed")),
    ],
    Ty::Any,
    support,
)
.borrow_objects();
macro_rules! at_location {
    ($id:ident,$name:literal,$kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("Beam.", $name),
            concat!("sympy.physics.continuum_mechanics.beam.Beam.", $name),
            "Beam",
            &[pos("self", Ty::Any), pos("loc", Ty::Any)],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
at_location!(GET_I, "_get_I", |c, a| get_i(c, &a.value(0), &a.value(1)));
at_location!(ROTATION_HINGE, "apply_rotation_hinge", hinge);
at_location!(SLIDING_HINGE, "apply_sliding_hinge", hinge);
// Reaction solves are staged around observable curve callbacks and writes.
pub fn reaction_error(error: Error) -> crate::NativeError {
    match error {
        Error::InvalidArgument(message) if message.trim_start().starts_with("nonlinear") => {
            Error::InvalidArgument(format!("{}{message}", bela_solvers::NONLINEAR_ERROR)).into()
        }
        error => error.into(),
    }
}
fn reaction_pairs(values: Vec<(Expr, Expr)>) -> Result<Value> {
    physics_data::own(Value::Dict(
        values
            .into_iter()
            .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
            .collect(),
    ))
}
fn solve_reactions(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let x = expression(c, &public_data(c, &object, "variable")?)?;
    let length = expression(c, &public_data(c, &object, "length")?)?;
    let rotation = list(c, &data(c, &object, "_rotation_hinge_symbols")?)?;
    let deflection = list(c, &data(c, &object, "_sliding_hinge_symbols")?)?;
    let shear = super::beam::resolved_shear(c, &object)?;
    let mut equations = vec![c.core.limit(&shear, &x, &length, "+")?];
    let moment = resolved(c, &object, "bending_moment")?;
    equations.push(c.core.limit(&moment, &x, &length, "+")?);
    for (boundary, method) in [
        ("shear_force", "shear_force"),
        ("bending_moment", "bending_moment"),
    ] {
        boundary_rows(c, &object, boundary, |position, value| {
            let curve = if method == "shear_force" {
                super::beam::resolved_shear(c, &object)?
            } else {
                resolved(c, &object, method)?
            };
            let pair = (expression(c, &position)?, expression(c, &value)?);
            let eq = c.core.beam_bc_eqs(&curve, &x, &[pair])?.remove(0);
            equations.push(c.core.beam_finite_terms(&eq)?);
            Ok(())
        })?;
    }
    let moment = resolved(c, &object, "bending_moment")?;
    let slope = c
        .core
        .add([c.core.beam_integrate(&moment, &x)?, c.core.symbol("C3")])?;
    boundary_rows(c, &object, "slope", |position, value| {
        equations.extend(c.core.beam_bc_eqs(
            &slope,
            &x,
            &[(expression(c, &position)?, expression(c, &value)?)],
        )?);
        Ok(())
    })?;
    let displacement = c
        .core
        .add([c.core.beam_integrate(&slope, &x)?, c.core.symbol("C4")])?;
    boundary_rows(c, &object, "deflection", |position, value| {
        equations.extend(c.core.beam_bc_eqs(
            &displacement,
            &x,
            &[(expression(c, &position)?, expression(c, &value)?)],
        )?);
        Ok(())
    })?;
    let reactions = a
        .varargs
        .iter()
        .map(|v| expression(c, v))
        .collect::<Result<Vec<_>>>()?;
    let rotation = rotation
        .iter()
        .map(|v| expression(c, v))
        .collect::<Result<Vec<_>>>()?;
    let deflection = deflection
        .iter()
        .map(|v| expression(c, v))
        .collect::<Result<Vec<_>>>()?;
    let solved = c
        .core
        .beam_split_solution(equations, &reactions, &rotation, &deflection)
        .map_err(reaction_error)?;
    for (name, values) in [
        ("_reaction_loads", solved.reactions),
        ("_rotation_jumps", solved.rotation_jumps),
        ("_deflection_jumps", solved.deflection_jumps),
    ] {
        put(c, &object, name, reaction_pairs(values)?)?;
    }
    // Re-read between stages: setters and symbolic .subs may mutate state.
    // Dictionaries must be installed before any .subs exception is raised.
    for name in ["_reaction_loads", "_rotation_jumps", "_deflection_jumps"] {
        let load = data(c, &object, "_load")?;
        let replacements = data(c, &object, name)?;
        let result = if let Value::Expr(ref e) = load {
            let Value::Dict(entries) =
                crate::object::argument::adapt(c, physics_data::projection(&replacements)?)?
            else {
                return Err(Error::Type("expected mapping".into()).into());
            };
            let pairs = entries
                .iter()
                .map(|(k, v)| Ok((expression(c, k)?, expression(c, v)?)))
                .collect::<Result<Vec<_>>>()?;
            Value::Expr(c.core.beam_substitute_reactions(e, &pairs)?)
        } else if matches!(load, Value::Int(_)) {
            return Err(Error::Attribute("'int' object has no attribute 'subs'".into()).into());
        } else {
            c.host
                .call_method(&load, "subs", vec![replacements], vec![])?
        };
        put(c, &object, "_load", result)?;
    }
    Ok(Value::None)
}

/// Iterate a retained boundary list lazily. Appends to the same list remain
/// visible; replacing the mapping entry does not replace an existing iterator.
fn boundary_rows(
    c: &Ctx<'_>,
    object: &Value,
    name: &str,
    mut visit: impl FnMut(Value, Value) -> Result<()>,
) -> Result<()> {
    let target = mapping_item(c, &data(c, object, "_boundary_conditions")?, name)?;
    let iterator = if let Value::Shared(owner) = &target
        && let Some(state) = owner.typed::<physics_data::Container>()
    {
        let mut index = 0;
        Value::iter(move || {
            let (Value::List(values) | Value::Tuple(values)) = physics_data::read(&state)? else {
                return Err(Error::Type("expected boundary sequence".into()).into());
            };
            let item = values.get(index).cloned();
            if item.is_some() {
                index += 1;
            }
            Ok(item)
        })
    } else {
        iterator(c, &target)?
    };
    while let Some(row) = c.host.next_item(&iterator)? {
        let row = self::iterator(c, &row)?;
        let first = c.host.next_item(&row)?.ok_or_else(|| {
            Error::InvalidArgument("not enough values to unpack (expected 2, got 0)".into())
        })?;
        let second = c.host.next_item(&row)?.ok_or_else(|| {
            Error::InvalidArgument("not enough values to unpack (expected 2, got 1)".into())
        })?;
        if c.host.next_item(&row)?.is_some() {
            return Err(
                Error::InvalidArgument("too many values to unpack (expected 2)".into()).into(),
            );
        }
        visit(first, second)?;
    }
    Ok(())
}

pub static SOLVE_REACTIONS: Op = Op::method(
    "Beam.solve_for_reaction_loads",
    "sympy.physics.continuum_mechanics.beam.Beam.solve_for_reaction_loads",
    "Beam",
    &[
        pos("self", Ty::Any),
        crate::op::varargs("reactions", Ty::Any),
    ],
    Ty::Any,
    solve_reactions,
)
.borrow_objects();

fn ild_equations(c: &Ctx<'_>, object: &Value, value: &Value) -> Result<Value> {
    let x = expression(c, &public_data(c, object, "variable")?)?;
    let a = expression(c, &public_data(c, object, "ild_variable")?)?;
    let load = expression(c, &public_data(c, object, "load")?)?;
    let (shear, moment) = c
        .core
        .beam_ild_equations(&load, &x, &a, &expression(c, value)?)?;
    Ok(Value::Tuple(vec![Value::Expr(shear), Value::Expr(moment)]))
}
fn ild_input(
    c: &Ctx<'_>,
    object: &Value,
    value: &Value,
    selected_curve: Option<bool>,
) -> Result<bela_physics::continuum::beam::BeamIldInput> {
    let fields = || -> Result<(Expr, Expr, Expr)> {
        Ok((
            expression(c, &public_data(c, object, "variable")?)?,
            expression(c, &public_data(c, object, "length")?)?,
            expression(c, &public_data(c, object, "ild_variable")?)?,
        ))
    };
    let early = if selected_curve.is_some() {
        Some(fields()?)
    } else {
        None
    };
    let curves = if c.host.overrides(object, "_solve_for_ild_equations") {
        c.host.call_method(
            object,
            "_solve_for_ild_equations",
            vec![value.clone()],
            vec![],
        )?
    } else {
        ild_equations(c, object, value)?
    };
    let curves = list(c, &curves)?;
    if curves.len() != 2 {
        return Err(Error::InvalidArgument(if curves.len() < 2 {
            format!(
                "not enough values to unpack (expected 2, got {})",
                curves.len()
            )
        } else {
            "too many values to unpack (expected 2)".into()
        })
        .into());
    }
    let (x, length, a) = match early {
        Some(v) => v,
        None => fields()?,
    };
    Ok(bela_physics::continuum::beam::BeamIldInput {
        x,
        length,
        a,
        value: expression(c, value)?,
        shear: if selected_curve == Some(true) {
            c.core.zero()
        } else {
            expression(c, &curves[0])?
        },
        moment: if selected_curve == Some(false) {
            c.core.zero()
        } else {
            expression(c, &curves[1])?
        },
    })
}
fn solve_ild_reactions(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let input = ild_input(c, &object, &a.value(1), None)?;
    let rotation = list(c, &data(c, &object, "_rotation_hinge_symbols")?)?;
    let deflection = list(c, &data(c, &object, "_sliding_hinge_symbols")?)?;
    let mut equations = c.core.beam_ild_reaction_ends(&input)?;
    for kind in ["shear_force", "bending_moment"] {
        boundary_rows(c, &object, kind, |pos, value| {
            let curve = if kind == "shear_force" {
                super::beam::resolved_shear(c, &object)?
            } else {
                resolved(c, &object, kind)?
            };
            equations.push(c.core.beam_ild_reaction_boundary(
                &input,
                kind,
                &curve,
                &expression(c, &pos)?,
                &expression(c, &value)?,
            )?);
            Ok(())
        })?;
    }
    let slope = c.core.add([
        c.core.beam_integrate(&input.moment, &input.x)?,
        c.core.symbol("C3"),
    ])?;
    boundary_rows(c, &object, "slope", |pos, value| {
        equations.push(c.core.beam_ild_reaction_boundary(
            &input,
            "slope",
            &slope,
            &expression(c, &pos)?,
            &expression(c, &value)?,
        )?);
        Ok(())
    })?;
    let displacement = c.core.add([
        c.core.beam_integrate(&slope, &input.x)?,
        c.core.symbol("C4"),
    ])?;
    boundary_rows(c, &object, "deflection", |pos, value| {
        equations.push(c.core.beam_ild_reaction_boundary(
            &input,
            "deflection",
            &displacement,
            &expression(c, &pos)?,
            &expression(c, &value)?,
        )?);
        Ok(())
    })?;
    let reactions = a
        .varargs
        .iter()
        .map(|v| expression(c, v))
        .collect::<Result<Vec<_>>>()?;
    let rotation = rotation
        .iter()
        .map(|v| expression(c, v))
        .collect::<Result<Vec<_>>>()?;
    let deflection = deflection
        .iter()
        .map(|v| expression(c, v))
        .collect::<Result<Vec<_>>>()?;
    let solved = c
        .core
        .beam_split_solution(equations, &reactions, &rotation, &deflection)
        .map_err(reaction_error)?;
    for (name, values) in [
        ("_ild_reactions", solved.reactions),
        ("_ild_rotations_jumps", solved.rotation_jumps),
        ("_ild_deflection_jumps", solved.deflection_jumps),
    ] {
        put(c, &object, name, reaction_pairs(values)?)?;
    }
    Ok(Value::None)
}
fn reaction_item(c: &Ctx<'_>, object: &Value, key: &Value) -> Result<Value> {
    let mapping = data(c, object, "_ild_reactions")?;
    if let Value::Dict(items) = physics_data::projection(&mapping)? {
        for (k, value) in items {
            if equal(c, &k, key)? {
                return Ok(value);
            }
        }
        Err(crate::NativeError::Key {
            key: key.clone(),
            message: c.host.to_str(key)?,
        })
    } else if matches!(mapping, Value::Shared(_)) {
        crate::object::slot::get_item(c, &mapping, key)
    } else {
        c.host
            .call_method(&mapping, "__getitem__", vec![key.clone()], vec![])
    }
}
fn solve_ild_curve(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let object = a.value(0);
    let moment = a.op.name == "Beam.solve_for_ild_moment";
    let input = ild_input(c, &object, &a.value(2), Some(moment))?;
    let distance = expression(c, &a.value(1))?;
    let (mut c1, mut c2) = c.core.beam_ild_curve_parts(&input, &distance, moment)?;
    for key in &a.varargs {
        let reaction = expression(c, key)?;
        let value = expression(c, &reaction_item(c, &object, key)?)?;
        c1 = c.core.subs(&c1, &reaction, &value)?;
        let value = expression(c, &reaction_item(c, &object, key)?)?;
        c2 = c.core.subs(&c2, &reaction, &value)?;
    }
    let result = c
        .core
        .beam_ild_curve_result(&input, &distance, moment, &c1, &c2)?;
    put(
        c,
        &object,
        if moment { "_ild_moment" } else { "_ild_shear" },
        Value::Expr(result),
    )?;
    Ok(Value::None)
}
macro_rules! ild_method {
    ($id:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("Beam.", $name),
            concat!("sympy.physics.continuum_mechanics.beam.Beam.", $name),
            "Beam",
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
ild_method!(
    ILD_EQUATIONS,
    "_solve_for_ild_equations",
    &[pos("self", Ty::Any), pos("value", Ty::Any)],
    |c, a| ild_equations(c, &a.value(0), &a.value(1))
);
ild_method!(
    ILD_REACTIONS,
    "solve_for_ild_reactions",
    &[
        pos("self", Ty::Any),
        pos("value", Ty::Any),
        crate::op::varargs("reactions", Ty::Any)
    ],
    solve_ild_reactions
);
ild_method!(
    ILD_SHEAR,
    "solve_for_ild_shear",
    &[
        pos("self", Ty::Any),
        pos("distance", Ty::Any),
        pos("value", Ty::Any),
        crate::op::varargs("reactions", Ty::Any)
    ],
    solve_ild_curve
);
ild_method!(
    ILD_MOMENT,
    "solve_for_ild_moment",
    &[
        pos("self", Ty::Any),
        pos("distance", Ty::Any),
        pos("value", Ty::Any),
        crate::op::varargs("reactions", Ty::Any)
    ],
    solve_ild_curve
);
