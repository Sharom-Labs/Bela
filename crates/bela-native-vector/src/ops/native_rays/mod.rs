//! Shared constructor and descriptors for affine rays.
use crate::op::{Kind, Lit, Param, Ty, kwonly, pos};
use crate::{Op, Result, Value};
use bela_core::{Error, Expr};
use bela_vector_core::rays::{self, Heading};

const SELF: Param = pos("self", Ty::Basic);

fn expr(result: bela_core::Result<Expr>) -> Result<Value> {
    Ok(Value::Expr(result?))
}

pub static RAY: Op = Op::function(
    "native.Ray",
    "sympy_bela.ext.native.Ray",
    &[
        Param {
            name: "origin",
            kind: Kind::KeywordOnly,
            ty: Ty::Basic,
            default: None,
        },
        kwonly("direction", Ty::Basic, Lit::None),
        kwonly("toward", Ty::Basic, Lit::None),
    ],
    Ty::Basic,
    |c, a| {
        let origin = a.expr(c, 0)?;
        match (a.value(1).is_none(), a.value(2).is_none()) {
            (false, true) => expr(rays::ray(
                c.core,
                &origin,
                Heading::Direction(&a.expr(c, 1)?),
            )),
            (true, false) => expr(rays::ray(c.core, &origin, Heading::Toward(&a.expr(c, 2)?))),
            _ => Err(Error::Type("Ray requires exactly one of direction or toward".into()).into()),
        }
    },
);

macro_rules! member {
    ($op:ident, $name:ident, $params:expr, $return:ident, $run:expr) => {
        pub static $op: Op = Op::method(
            concat!("NativeRay.", stringify!($name)),
            concat!("sympy_bela.ext.native.Ray.", stringify!($name)),
            "NativeRay",
            $params,
            Ty::$return,
            $run,
        );
    };
}

member!(ORIGIN, origin, &[SELF], Basic, |c, a| expr(rays::origin(
    c.core,
    &a.expr(c, 0)?
)));
member!(DIRECTION, direction, &[SELF], Basic, |c, a| expr(
    rays::direction(c.core, &a.expr(c, 0)?)
));
member!(
    AT_DISTANCE,
    at_distance,
    &[SELF, pos("s", Ty::Expr)],
    Basic,
    |c, a| expr(rays::at_distance(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?))
);
member!(
    AT_PARAMETER,
    at_parameter,
    &[SELF, pos("t", Ty::Expr)],
    Basic,
    |c, a| expr(rays::at_parameter(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?))
);
member!(NORMALIZED, normalized, &[SELF], Basic, |c, a| expr(
    rays::normalized(c.core, &a.expr(c, 0)?)
));
// Undecided is the native `Unknown`, which refuses a truth value.
member!(IS_UNIT, direction_is_unit, &[SELF], Any, |c, a| Ok(
    rays::direction_is_unit(c.core, &a.expr(c, 0)?)?.map_or_else(
        || crate::unknown::value("whether the ray's direction is a unit vector", None),
        Value::Bool
    )
));

crate::register_ops! { RAY, ORIGIN, DIRECTION, AT_DISTANCE, AT_PARAMETER, NORMALIZED, IS_UNIT }
