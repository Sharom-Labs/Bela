//! The same Rotation argument binding and kernels serve C and Python.
use crate::op::{Kind, Param, Ty, pos};
use crate::{Args, Ctx, Items, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_native_matrix_support::matrix_support::dense_view as dense_matrix;
use bela_vector_core::{native_matrix::from_matrix, rotation as r, transforms as t};

const RECEIVER: &str = "NativeRotation";
const SELF: Param = pos("self", Ty::Basic);
const ANGLE: Param = pos("angle", Ty::Expr);
const SEQUENCE: Param = pos("seq", Ty::Str);
const AXES: Param = keyword("axes", Ty::Str);

const fn keyword(name: &'static str, ty: Ty) -> Param {
    Param {
        name,
        kind: Kind::KeywordOnly,
        ty,
        default: None,
    }
}

fn expr(result: bela_core::Result<Expr>) -> Result<Value> {
    Ok(Value::Expr(result?))
}

fn tuple(items: impl IntoIterator<Item = Expr>) -> Value {
    Value::Tuple(items.into_iter().map(Value::Expr).collect())
}

fn dimension(c: &Ctx<'_>, a: &Args) -> Result<usize> {
    usize::try_from(c.index(&a.value(0), "n")?)
        .map_err(|_| Error::InvalidArgument("dimension must be a positive integer".into()).into())
}

macro_rules! class_ops {
    ($($op:ident, $name:literal, $params:expr, $ty:ident, $run:expr; $($static:ident)?),* $(,)?) => {
        $(pub static $op: Op = Op::method(
            concat!("NativeRotation.", $name), concat!("sympy_bela.ext.native.Rotation.", $name),
            RECEIVER, $params, Ty::$ty, $run,
        )$(.$static())?;)*
    };
}

class_ops! {
    AXIS_ANGLE, "axis_angle", &[pos("axis", Ty::Basic), ANGLE], Basic,
        |c,a| expr(r::axis_angle(c.core, &a.expr(c,0)?, &a.expr(c,1)?)); staticmethod,
    QUATERNION, "quaternion", &[keyword("w",Ty::Expr),keyword("x",Ty::Expr),keyword("y",Ty::Expr),keyword("z",Ty::Expr)], Basic,
        |c,a| expr(r::quaternion(c.core, [a.expr(c,0)?,a.expr(c,1)?,a.expr(c,2)?,a.expr(c,3)?])); staticmethod,
    EULER, "euler", &[SEQUENCE, pos("angles",Ty::Any), AXES], Basic,
        |c,a| {
            let Some(Items::Sequence(values)) = c.items(&a.value(1))? else {
                return Err(Error::Type("Euler angles must be a sequence".into()).into());
            };
            let angles = values.iter().map(|item| c.sympify_expr(item)).collect::<Result<Vec<_>>>()?;
            expr(r::euler(c.core, &c.string(&a.value(0),"seq")?, &angles, &c.string(&a.value(2),"axes")?))
        }; staticmethod,
    MATRIX, "matrix", &[pos("M", Ty::Matrix)], Basic,
        |c,a| expr(r::matrix(c.core, &dense_matrix(c, &a.value(0))?)); staticmethod,
    FROM_TO, "from_to", &[pos("u",Ty::Basic),pos("v",Ty::Basic)], Basic,
        |c,a| expr(r::from_to(c.core, &a.expr(c,0)?, &a.expr(c,1)?)); staticmethod,
    PLANAR, "planar", &[pos("theta",Ty::Expr)], Basic,
        |c,a| expr(r::planar(c.core,&a.expr(c,0)?)); staticmethod,
    IDENTITY, "identity", &[pos("n",Ty::Int)], Basic,
        |c,a| expr(r::identity(c.core,dimension(c,a)?)); staticmethod,
    APPLY, "__call__", &[SELF,pos("value",Ty::Basic)], Basic,
        |c,a| expr(t::apply(c.core,&a.expr(c,0)?,&a.expr(c,1)?));,
    COMPOSE, "__mul__", &[SELF,pos("other",Ty::Any)], Any,
        |c,a| super::native_transforms::multiply::multiply(c, &a.expr(c,0)?, a.value(1));,
    INVERSE, "inverse", &[SELF], Basic, |c,a| expr(t::inverse(c.core,&a.expr(c,0)?));,
    ANGLE_VALUE, "angle", &[SELF], Expr, |c,a| expr(r::angle(c.core,&a.expr(c,0)?));,
    AXIS, "axis", &[SELF], Basic, |c,a| expr(r::axis(c.core,&a.expr(c,0)?));,
    TO_MATRIX, "to_matrix", &[SELF], Basic,
        |c,a| expr(from_matrix(c.core,r::to_matrix(c.core,&a.expr(c,0)?)?));,
    TO_QUATERNION, "to_quaternion", &[SELF], Any,
        |c,a| Ok(tuple(r::to_quaternion(c.core,&a.expr(c,0)?)?));,
    TO_AXIS_ANGLE, "to_axis_angle", &[SELF], Any,
        |c,a| { let (u,theta) = r::to_axis_angle(c.core,&a.expr(c,0)?)?; Ok(tuple([u,theta])) };,
    TO_EULER, "to_euler", &[SELF,SEQUENCE,AXES], Any,
        |c,a| Ok(tuple(r::to_euler(c.core,&a.expr(c,0)?,&c.string(&a.value(1),"seq")?,&c.string(&a.value(2),"axes")?)?));,
}

pub static SO: Op = Op::function(
    "native.SO",
    "sympy_bela.ext.native.SO",
    &[pos("n", Ty::Int)],
    Ty::Basic,
    |c, a| expr(r::so(c.core, dimension(c, a)?)),
);
pub static SLERP: Op = Op::method(
    "NativeRotation.slerp",
    "sympy_bela.ext.native.Rotation.slerp",
    "NativeRotation",
    &[SELF, pos("b", Ty::Basic), pos("t", Ty::Expr)],
    Ty::Basic,
    |c, a| {
        expr(r::slerp(
            c.core,
            &a.expr(c, 0)?,
            &a.expr(c, 1)?,
            &a.expr(c, 2)?,
        ))
    },
);

crate::register_ops! {
    SO, AXIS_ANGLE, QUATERNION, EULER, MATRIX, FROM_TO, PLANAR, IDENTITY,
    APPLY, COMPOSE, INVERSE, ANGLE_VALUE, AXIS, TO_MATRIX, TO_QUATERNION,
    TO_AXIS_ANGLE, TO_EULER, SLERP,
}
