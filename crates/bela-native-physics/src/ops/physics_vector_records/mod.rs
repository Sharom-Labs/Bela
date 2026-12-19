//! Classical-vector record policies shared by native and hosted callers.
pub mod coordinate;
pub mod frame;
pub mod frame_graph;
pub mod frame_orientation;
pub mod frame_queries;
pub mod frame_rotations;
pub mod frame_state;
pub mod kinematics;
pub mod partial_velocity;
pub mod point;

use crate::object::base;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::Error;

pub fn check_frame(c: &Ctx<'_>, frame: &Value) -> Result<()> {
    let class = base::global_value(
        c,
        "sympy.physics.vector.frame",
        "ReferenceFrame",
        Value::ClassIdentity(frame::CLASS.identity()),
    )?;
    if !c.host.instance_of(frame, &class)? {
        let wanted = base::construct(c, &class, vec![Value::str("A")], vec![])?;
        let message = format!(
            "Expected an instance of {}, but received object '{}' of {}.",
            c.host.type_repr(&wanted),
            c.host.to_str(frame)?,
            c.host.type_repr(frame),
        );
        return Err(crate::NativeError::Raised {
            module: "sympy.physics.vector.vector",
            class: "VectorTypeError",
            args: vec![frame.clone(), wanted],
            message,
        });
    }
    Ok(())
}

static FRAME_CHECK: Op = Op::function(
    "_slim_ph4_frame_check",
    "sympy_bela._sympy_bela._frame_check",
    &[pos("frame", Ty::Any)],
    Ty::Any,
    |c, a| {
        check_frame(c, &a.value(0))?;
        Ok(Value::None)
    },
)
.borrow_objects();

pub fn check_vector(c: &Ctx<'_>, vector: &Value) -> Result<()> {
    let class = match c
        .host
        .native_class_object(&crate::ops::physics_vector_owner108::CLASS)?
    {
        Some(class) => class,
        None => Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
    };
    if !c.host.instance_of(vector, &class)? {
        return Err(Error::Type("A Vector must be supplied".into()).into());
    }
    Ok(())
}

pub mod dyadic_arithmetic;
pub mod dyadic_batch;
pub mod dyadic_format;
pub mod dyadic_products;
pub mod dyadic_state;
pub mod dyadic_transform;
pub mod fieldfunctions;
pub mod vector_add;
pub mod vector_arithmetic;
pub mod vector_extra;
pub mod vector_format;
pub mod vector_functions;
pub mod vector_native;
pub mod vector_transform;

static VECTOR_CHECK: Op = Op::function(
    "_slim_ph4_vector_check",
    "sympy_bela._sympy_bela._slim_ph4_vector_check",
    &[pos("value", Ty::Any)],
    Ty::Any,
    |c, a| {
        let value = a.value(0);
        check_vector(c, &value)?;
        Ok(value)
    },
)
.borrow_objects();

crate::register_ops! { FRAME_CHECK, VECTOR_CHECK, }
