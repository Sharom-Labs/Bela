//! Transform constructors, inherited operations and the mirror pair bridge.
use crate::op::{Kind, Lit, Param, Ty, kwonly, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_native_matrix_support::matrix_support::dense_view as dense_matrix;
use bela_vector_core::{native_matrix::from_matrix, transforms as t};

pub(crate) mod multiply;

const SELF: Param = pos("self", Ty::Basic);
const VALUE: Param = pos("value", Ty::Basic);
const SHIFT: Param = keyword("translation", Ty::Basic);
const DIM: Param = pos("n", Ty::Int);

const fn keyword(name: &'static str, ty: Ty) -> Param {
    Param {
        name,
        kind: Kind::KeywordOnly,
        ty,
        default: None,
    }
}

fn expr(e: bela_core::Result<Expr>) -> Result<Value> {
    Ok(Value::Expr(e?))
}

fn dimension(c: &Ctx<'_>, a: &Args) -> Result<usize> {
    usize::try_from(c.index(&a.value(0), "n")?)
        .map_err(|_| Error::InvalidArgument("dimension must be a positive integer".into()).into())
}

macro_rules! function {
    ($op:ident, $name:literal, $params:expr, $run:expr) => {
        pub static $op: Op = Op::function(
            concat!("native.", $name),
            concat!("sympy_bela.ext.native.", $name),
            $params,
            Ty::Basic,
            $run,
        );
    };
}

macro_rules! method {
    ($op:ident, $class:literal, $py:literal, $name:literal, $params:expr, $ty:ident, $run:expr $(, $static:ident)?) => {
        pub static $op: Op = Op::method(concat!($class,".",$name),concat!("sympy_bela.ext.native.",$py,".",$name),$class,$params,Ty::$ty,$run)$(.$static())?;
    };
}

function!(SE, "SE", &[DIM], |c, a| expr(t::se(
    c.core,
    dimension(c, a)?
)));
function!(
    RIGID,
    "RigidTransform",
    &[keyword("rotation", Ty::Basic), SHIFT],
    |c, a| expr(t::rigid(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?))
);
function!(
    AFFINE,
    "AffineTransform",
    &[keyword("linear", Ty::Matrix), SHIFT],
    |c, a| expr(t::affine(
        c.core,
        &dense_matrix(c, &a.value(0))?,
        &a.expr(c, 1)?
    ))
);
function!(
    REFLECTION,
    "Reflection",
    &[pos("normal", Ty::Basic)],
    |c, a| expr(t::reflection(c.core, &a.expr(c, 0)?))
);

method!(
    APPLY,
    "NativeAffineTransform",
    "AffineTransform",
    "__call__",
    &[SELF, VALUE],
    Basic,
    |c, a| expr(t::apply(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?))
);
method!(
    COMPOSE,
    "NativeAffineTransform",
    "AffineTransform",
    "__mul__",
    &[SELF, pos("other", Ty::Any)],
    Any,
    |c, a| multiply::multiply(c, &a.expr(c, 0)?, a.value(1))
);
method!(
    RMUL,
    "NativeAffineTransform",
    "AffineTransform",
    "__rmul__",
    &[SELF, pos("other", Ty::Any)],
    Any,
    |c, a| multiply::multiply_right(c, &a.expr(c, 0)?, &a.value(1))
);
method!(
    INVERSE,
    "NativeAffineTransform",
    "AffineTransform",
    "inverse",
    &[SELF],
    Basic,
    |c, a| expr(t::inverse(c.core, &a.expr(c, 0)?))
);
method!(
    MATRIX,
    "NativeAffineTransform",
    "AffineTransform",
    "to_homogeneous_matrix",
    &[SELF],
    Basic,
    |c, a| expr(from_matrix(
        c.core,
        t::homogeneous_matrix(c.core, &a.expr(c, 0)?)?
    ))
);

method!(
    LINEAR,
    "NativeAffineTransform",
    "AffineTransform",
    "linear",
    &[SELF],
    Basic,
    |c, a| expr(from_matrix(c.core, t::linear(c.core, &a.expr(c, 0)?)?))
);
method!(
    AFFINE_TRANSLATION,
    "NativeAffineTransform",
    "AffineTransform",
    "translation",
    &[SELF],
    Basic,
    |c, a| expr(t::translation(c.core, &a.expr(c, 0)?))
);

method!(
    IDENTITY,
    "NativeRigidTransform",
    "RigidTransform",
    "identity",
    &[DIM],
    Basic,
    |c, a| expr(t::rigid_identity(c.core, dimension(c, a)?)),
    staticmethod
);
method!(
    TRANSLATION,
    "NativeRigidTransform",
    "RigidTransform",
    "translation",
    &[pos("t", Ty::Basic)],
    Basic,
    |c, a| {
        let value = a.expr(c, 0)?;
        if t::is_rigid(&value) {
            expr(t::translation(c.core, &value))
        } else {
            expr(t::translated(c.core, &value))
        }
    },
    staticmethod
);
method!(
    ROTATION,
    "NativeRigidTransform",
    "RigidTransform",
    "rotation",
    &[SELF],
    Basic,
    |c, a| expr(t::rotation(c.core, &a.expr(c, 0)?))
);

method!(
    FROM_REFLECTIONS,
    "NativeRotation",
    "Rotation",
    "from_reflections",
    &[pos("n1", Ty::Basic), pos("n2", Ty::Basic)],
    Basic,
    |c, a| expr(t::from_reflections(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?)),
    staticmethod
);
method!(
    TO_REFLECTIONS,
    "NativeRotation",
    "Rotation",
    "to_reflections",
    &[SELF, kwonly("first", Ty::Basic, Lit::None)],
    Any,
    |c, a| {
        let first = if a.value(1).is_none() {
            None
        } else {
            Some(a.expr(c, 1)?)
        };
        let (a, b) = t::to_reflections(c.core, &a.expr(c, 0)?, first.as_ref())?;
        Ok(Value::Tuple(vec![Value::Expr(a), Value::Expr(b)]))
    }
);

crate::register_ops! {
    SE, RIGID, AFFINE, REFLECTION, APPLY, COMPOSE, INVERSE, MATRIX, LINEAR, AFFINE_TRANSLATION,
    IDENTITY, TRANSLATION, ROTATION, FROM_REFLECTIONS, TO_REFLECTIONS, RMUL,
}
