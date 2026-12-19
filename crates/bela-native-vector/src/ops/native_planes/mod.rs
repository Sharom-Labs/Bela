//! Shared native descriptors for oriented affine planes.
use crate::op::{Kind, Param, Ty, pos};
use crate::{Op, Result, Value};
use bela_core::Expr;
use bela_vector_core::planes;

const fn keyword(name: &'static str) -> Param {
    Param {
        name,
        kind: Kind::KeywordOnly,
        ty: Ty::Basic,
        default: None,
    }
}

fn expr(result: bela_core::Result<Expr>) -> Result<Value> {
    Ok(Value::Expr(result?))
}

pub static PLANE: Op = Op::function(
    "native.Plane",
    "sympy_bela.ext.native.Plane",
    &[keyword("point"), keyword("normal")],
    Ty::Basic,
    |c, a| expr(planes::plane(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?)),
);

const SELF: Param = pos("self", Ty::Basic);
pub static THROUGH: Op = Op::method(
    "NativePlane.through",
    "sympy_bela.ext.native.Plane.through",
    "NativePlane",
    &[
        pos("a", Ty::Basic),
        pos("b", Ty::Basic),
        pos("c", Ty::Basic),
    ],
    Ty::Basic,
    |c, a| {
        expr(planes::through(
            c.core,
            &a.expr(c, 0)?,
            &a.expr(c, 1)?,
            &a.expr(c, 2)?,
        ))
    },
)
.staticmethod();

pub static NORMAL: Op = Op::method(
    "NativePlane.normal",
    "sympy_bela.ext.native.Plane.normal",
    "NativePlane",
    &[SELF],
    Ty::Basic,
    |c, a| expr(planes::normal(c.core, &a.expr(c, 0)?)),
);

pub static SIGNED_DISTANCE: Op = Op::method(
    "NativePlane.signed_distance",
    "sympy_bela.ext.native.Plane.signed_distance",
    "NativePlane",
    &[SELF, pos("q", Ty::Basic)],
    Ty::Expr,
    |c, a| {
        expr(planes::signed_distance(
            c.core,
            &a.expr(c, 0)?,
            &a.expr(c, 1)?,
        ))
    },
);

crate::register_ops! { PLANE, THROUGH, NORMAL, SIGNED_DISTANCE }
