//! Frame rotations over shared kinematics and runtime argument protocols.
use super::{
    check_frame,
    kinematics::{SourceKin, call, item},
};
use crate::object::{attr, base, dict, iter, list, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value, raw_ops};
use num_traits::ToPrimitive;
use bela_core::{Error, Expr, Integer};
use bela_physics::{prelude::VectorOrientContext, vector::kinematics};

fn store(c: &Ctx<'_>, this: &Value, parent: &Value, velocity: Value) -> Result<()> {
    slot::set_item(
        c,
        &attr::get(c, this, "_ang_vel_dict")?,
        parent.clone(),
        velocity.clone(),
    )?;
    slot::set_item(
        c,
        &attr::get(c, parent, "_ang_vel_dict")?,
        this.clone(),
        raw_ops::negate(c, &velocity)?,
    )?;
    attr::set(
        c,
        this,
        "_var_dict",
        Value::Shared(dict::new(dict::Flavor::Dict).object()),
    )
}

fn scalar(c: &Ctx<'_>, value: &Value, op: impl FnOnce(&Value) -> Result<()>) -> Result<Expr> {
    match c.sympify_expr(value) {
        Ok(value) => Ok(value),
        Err(error) => {
            op(value)?;
            Err(error)
        }
    }
}

fn amounts(c: &Ctx<'_>, values: &Value) -> Result<Vec<Value>> {
    let class = base::global_value(
        c,
        "sympy.physics.vector",
        "Vector",
        Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
    )?;
    let values = iter::items(c, values)?;
    values
        .into_iter()
        .map(|value| {
            if c.host.instance_of(&value, &class)? {
                Ok(value)
            } else {
                c.sympify(&value)
            }
        })
        .collect()
}

pub static ROT: Op = Op::method(
    "ReferenceFrame._rot",
    "sympy.physics.vector.frame.ReferenceFrame._rot",
    "ReferenceFrame",
    &[
        pos("self", Ty::Any),
        pos("axis", Ty::Any),
        pos("angle", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let axis = a.value(1);
        let angle = a.value(2);
        let mut normalized = None;
        for i in 1..=3 {
            if c.host.eq(&axis, &Value::int(i)).unwrap_or(false) {
                normalized = Some(i as usize);
                break;
            }
        }
        let Some(axis) = normalized else {
            return Ok(Value::None);
        };
        let angle = scalar(c, &angle, |value| {
            call(c, "cos", vec![value.clone()]).map(drop)
        })?;
        Ok(Value::Expr(c.core.pv_rot(axis, &angle)?))
    },
)
.source_frame();

pub static PARSE: Op = Op::method(
    "ReferenceFrame._parse_consecutive_rotations",
    "sympy.physics.vector.frame.ReferenceFrame._parse_consecutive_rotations",
    "ReferenceFrame",
    &[
        pos("self", Ty::Any),
        pos("angles", Ty::Any),
        pos("rotation_order", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let values = amounts(c, &a.value(1))?;
        let axes = super::frame_orientation::order_axes(
            &c.host.to_str(&a.value(2))?,
            "The rotation order is not a valid order.",
        )?;
        if !(values.len() == (3 & axes.len()) && (3 & axes.len()) == 3) {
            return Err(Error::Type("Body orientation takes 3 values & 3 orders".into()).into());
        }
        let mut matrices = Vec::new();
        for (axis, angle) in axes.iter().zip(&values) {
            matrices.push(attr::call(
                c,
                &a.value(0),
                "_rot",
                vec![Value::int(*axis as i64), angle.clone()],
            )?);
        }
        Ok(Value::Tuple(vec![
            Value::Shared(list::new(values).object()),
            Value::Shared(
                list::new(
                    axes.into_iter()
                        .map(|axis| Value::int(axis as i64))
                        .collect(),
                )
                .object(),
            ),
            Value::Shared(list::new(matrices).object()),
        ]))
    },
)
.source_frame();

fn consecutive(c: &Ctx<'_>, a: &Args, space: bool) -> Result<Value> {
    let this = a.value(0);
    let parent = a.value(1);
    check_frame(c, &parent)?;
    let parsed = attr::call(
        c,
        &this,
        "_parse_consecutive_rotations",
        vec![a.value(2), a.value(3)],
    )?;
    let mut values = Vec::new();
    for i in 0..3 {
        values.push(c.convert(&item(c, &item(c, &parsed, 0)?, i)?)?);
    }
    let axes = iter::items(c, &item(c, &parsed, 1)?)?
        .iter()
        .map(|axis| {
            let index = c.host.index_integer(axis)?;
            let unsigned = index.to_big().to_u64().ok_or_else(|| {
                Error::Overflow(if index < Integer::from(0) {
                    "can't convert negative int to unsigned".into()
                } else {
                    "int too big to convert".into()
                })
            })?;
            usize::try_from(unsigned).map_err(|error| Error::Overflow(error.to_string()).into())
        })
        .collect::<Result<Vec<_>>>()?;
    kinematics::orient_consecutive(&mut SourceKin { c }, &this, &parent, &values, &axes, space)?;
    Ok(Value::None)
}

macro_rules! consecutive_op {
    ($id:ident,$name:literal,$qualified:literal,$space:expr) => {
        pub static $id: Op = Op::method(
            $name,
            $qualified,
            "ReferenceFrame",
            &[
                pos("self", Ty::Any),
                pos("parent", Ty::Any),
                pos("angles", Ty::Any),
                pos("rotation_order", Ty::Any),
            ],
            Ty::Any,
            |c, a| consecutive(c, a, $space),
        )
        .source_frame();
    };
}
consecutive_op!(
    BODY,
    "ReferenceFrame.orient_body_fixed",
    "sympy.physics.vector.frame.ReferenceFrame.orient_body_fixed",
    false
);
consecutive_op!(
    SPACE,
    "ReferenceFrame.orient_space_fixed",
    "sympy.physics.vector.frame.ReferenceFrame.orient_space_fixed",
    true
);

pub static W_DIFF: Op = Op::method(
    "ReferenceFrame._w_diff_dcm",
    "sympy.physics.vector.frame.ReferenceFrame._w_diff_dcm",
    "ReferenceFrame",
    &[pos("self", Ty::Any), pos("otherframe", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::w_diff_dcm(&mut SourceKin { c }, &a.value(0), &a.value(1)),
)
.source_frame();

fn explicit(c: &Ctx<'_>, a: &Args, transpose: bool) -> Result<Value> {
    let this = a.value(0);
    let parent = a.value(1);
    let dcm = a.value(2);
    check_frame(c, &parent)?;
    let class = base::global_value(
        c,
        "sympy.matrices.matrixbase",
        "MatrixBase",
        Value::Class("MatrixBase".into()),
    )?;
    if !c.host.instance_of(&dcm, &class)? {
        return Err(Error::Type("Amounts must be a SymPy Matrix type object.".into()).into());
    }
    if transpose {
        attr::call(
            c,
            &this,
            "orient_dcm",
            vec![parent, attr::get(c, &dcm, "T")?],
        )?;
        return Ok(Value::None);
    }
    attr::call(
        c,
        &this,
        "_dcm",
        vec![parent.clone(), attr::get(c, &dcm, "T")?],
    )?;
    let velocity = attr::call(c, &this, "_w_diff_dcm", vec![parent.clone()])?;
    store(c, &this, &parent, velocity)?;
    Ok(Value::None)
}
macro_rules! explicit_op {
    ($id:ident,$name:literal,$qualified:literal,$transpose:expr) => {
        pub static $id: Op = Op::method(
            $name,
            $qualified,
            "ReferenceFrame",
            &[
                pos("self", Ty::Any),
                pos("parent", Ty::Any),
                pos("dcm", Ty::Any),
            ],
            Ty::Any,
            |c, a| explicit(c, a, $transpose),
        )
        .source_frame();
    };
}
explicit_op!(
    EXPLICIT,
    "ReferenceFrame.orient_explicit",
    "sympy.physics.vector.frame.ReferenceFrame.orient_explicit",
    true
);
explicit_op!(
    DCM,
    "ReferenceFrame.orient_dcm",
    "sympy.physics.vector.frame.ReferenceFrame.orient_dcm",
    false
);

pub static QUATERNION: Op = Op::method(
    "ReferenceFrame.orient_quaternion",
    "sympy.physics.vector.frame.ReferenceFrame.orient_quaternion",
    "ReferenceFrame",
    &[
        pos("self", Ty::Any),
        pos("parent", Ty::Any),
        pos("numbers", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let parent = a.value(1);
        check_frame(c, &parent)?;
        let values = amounts(c, &a.value(2))?;
        if values.len() != 4 {
            return Err(Error::Type("Amounts are a list or tuple of length 4".into()).into());
        }
        let values = values
            .iter()
            .map(|value| {
                scalar(c, value, |value| {
                    raw_ops::natural_power(c, value, 2).map(drop)
                })
            })
            .collect::<Result<Vec<_>>>()?;
        kinematics::orient_quaternion(&mut SourceKin { c }, &this, &parent, &values)?;
        Ok(Value::None)
    },
)
.source_frame();

crate::register_ops! { ROT,PARSE,BODY,SPACE,W_DIFF,EXPLICIT,DCM,QUATERNION, }
