//! Partial-velocity container policy and shared coefficient extraction.
use super::kinematics::{NativeKin, item};
use crate::object::{attr, base, iter, list};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::Error;

fn iterable(c: &Ctx<'_>, predicate: &Value, value: &Value) -> Result<bool> {
    if matches!(predicate, Value::Builtin("_physics_iterable")) {
        return Ok(list::of(value).is_some() || c.host.iterable(value)?);
    }
    c.truthy(&base::construct(c, predicate, vec![value.clone()], vec![])?)
}

pub fn partials(c: &Ctx<'_>, velocities: &Value, speeds: &Value) -> Result<Value> {
    let predicate = base::global_value(
        c,
        "sympy.utilities.iterables",
        "iterable",
        Value::Builtin("_physics_iterable"),
    )?;
    if !iterable(c, &predicate, velocities)? {
        return Err(
            Error::Type("Velocity vectors must be contained in an iterable.".into()).into(),
        );
    }
    if !iterable(c, &predicate, speeds)? {
        return Err(
            Error::Type("Generalized speeds must be contained in an iterable".into()).into(),
        );
    }
    let cursor = iter::of(c, speeds)?;
    let mut generalized = Vec::new();
    while let Some(speed) = c.host.next_object(&cursor)? {
        generalized.push(c.sympify_expr(&speed)?);
    }
    let velocities = iter::items(c, velocities)?;
    let rows = bela_physics::vector::kinematics::partial_velocities(
        &mut NativeKin { c },
        &velocities,
        &generalized,
    )?;
    Ok(Value::Shared(
        list::new(
            rows.into_iter()
                .map(|row| Value::Shared(list::new(row).object()))
                .collect(),
        )
        .object(),
    ))
}

pub static PARTIAL_VELOCITY: Op = Op::function(
    "partial_velocity",
    "sympy.physics.vector.functions.partial_velocity",
    &[
        pos("vel_vecs", Ty::Any),
        pos("gen_speeds", Ty::Any),
        pos("frame", Ty::Any),
    ],
    Ty::Any,
    |c, a| partials(c, &a.value(0), &a.value(1)),
)
.borrow_objects();

pub fn unpack(c: &Ctx<'_>, result: &Value) -> Result<Value> {
    let row = item(c, result, 0)?;
    if c.host.len_object(&row)? == 1 {
        item(c, &row, 0)
    } else {
        Ok(Value::Tuple(iter::items(c, &row)?))
    }
}

pub fn point(c: &Ctx<'_>, this: &Value, frame: &Value, speeds: Value) -> Result<Value> {
    let velocity = attr::call(c, this, "vel", vec![frame.clone()])?;
    let function = base::global_value(
        c,
        "sympy.physics.vector.functions",
        "partial_velocity",
        Value::Builtin("_physics_partial_velocity"),
    )?;
    let velocities = Value::Shared(list::new(vec![velocity]).object());
    let result = if matches!(function, Value::Builtin("_physics_partial_velocity")) {
        partials(c, &velocities, &speeds)?
    } else {
        base::construct(
            c,
            &function,
            vec![velocities, speeds, frame.clone()],
            vec![],
        )?
    };
    unpack(c, &result)
}

crate::register_ops! { PARTIAL_VELOCITY, FRAME_PARTIAL, POINT_PARTIAL, AR3_ADAPTER_VECTOR_PARTIAL, AR3_ADAPTER_FRAME_PARTIAL, }

pub static FRAME_PARTIAL: Op = Op::function(
    "_slim_ph4_frame_partial",
    "sympy_bela._sympy_bela._frame_partial",
    &[
        pos("self", Ty::Any),
        pos("frame", Ty::Any),
        pos("gen_speeds", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let velocity = attr::call(c, &a.value(0), "ang_vel_in", vec![a.value(1)])?;
        let result = partials(
            c,
            &Value::Shared(list::new(vec![velocity]).object()),
            &a.value(2),
        )?;
        unpack(c, &result)
    },
)
.borrow_objects();

pub static POINT_PARTIAL: Op = Op::function(
    "_slim_ph4_point_partial",
    "sympy_bela._sympy_bela._point_partial",
    &[
        pos("self", Ty::Any),
        pos("frame", Ty::Any),
        pos("gen_speeds", Ty::Any),
    ],
    Ty::Any,
    |c, a| point(c, &a.value(0), &a.value(1), a.value(2)),
)
.borrow_objects();

// Legacy adapter metadata; share the registered kernel and protocol flags.
pub static AR3_ADAPTER_VECTOR_PARTIAL: Op = {
    let mut op = Op::function_alias(
        &PARTIAL_VELOCITY,
        "_adapter.ar3._vector_partial",
        "sympy_bela._runtime.adapter.ar3._vector_partial",
    )
    .source_documentation(None);
    op.params = &[
        pos("vels", Ty::Any),
        pos("speeds", Ty::Any),
        pos("_frame", Ty::Any),
    ];
    op.bind_policy.diagnostic_name = Some("_vector_partial");
    op
};

// Legacy adapter metadata; share the registered kernel and protocol flags.
pub static AR3_ADAPTER_FRAME_PARTIAL: Op = {
    let mut op = Op::function_alias(
        &FRAME_PARTIAL,
        "_adapter.ar3._frame_partial",
        "sympy_bela._runtime.adapter.ar3._frame_partial",
    )
    .source_documentation(None);
    op.params = &[
        pos("this", Ty::Any),
        pos("frame", Ty::Any),
        pos("speeds", Ty::Any),
    ];
    op.bind_policy.diagnostic_name = Some("_frame_partial");
    op
};
