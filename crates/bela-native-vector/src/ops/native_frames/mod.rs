//! Native frame values and common Python/C property and path descriptors.
use crate::op::{Lit, Ty, kwonly, pos, varargs};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_vector_core::frames as f;

const SELF: crate::op::Param = pos("self", Ty::Basic);

pub(super) fn optional_frame(c: &Ctx<'_>, frame: Value) -> Result<Option<Expr>> {
    if frame.is_none() || c.string_value(&frame).as_deref() == Some("world") {
        return Ok(None);
    }
    let frame = c.basic(&frame)?;
    if f::is_frame(&frame) {
        Ok(Some(frame))
    } else {
        Err(Error::Type("expected a Frame".into()).into())
    }
}

fn expr(value: bela_core::Result<Expr>) -> Result<Value> {
    Ok(Value::Expr(value?))
}
fn tuple(values: Vec<Expr>) -> Value {
    Value::Tuple(values.into_iter().map(Value::Expr).collect())
}
fn tree_value(tree: f::FrameTree) -> Value {
    Value::Tuple(vec![
        Value::Expr(tree.frame),
        Value::Tuple(tree.children.into_iter().map(tree_value).collect()),
    ])
}

macro_rules! function {
    ($op:ident,$name:literal,$params:expr,$ty:ident,$run:expr) => {
        pub static $op: Op = Op::function(
            concat!("native.", $name),
            concat!("sympy_bela.ext.native.", $name),
            $params,
            Ty::$ty,
            $run,
        );
    };
}
macro_rules! member {
    ($op:ident,$name:literal,$params:expr,$ty:ident,$run:expr) => {
        pub static $op: Op = Op::method(
            concat!("NativeFrame.", $name),
            concat!("sympy_bela.ext.native.Frame.", $name),
            "NativeFrame",
            $params,
            Ty::$ty,
            $run,
        );
    };
}

function!(WORLD, "world", &[], Basic, |c, _| Ok(Value::Expr(
    f::world(c.core)
)));
function!(
    FRAME,
    "Frame",
    &[
        pos("name", Ty::Str),
        kwonly("parent", Ty::Any, Lit::None),
        kwonly("pose", Ty::Basic, Lit::None)
    ],
    Basic,
    |c, a| {
        let parent = optional_frame(c, a.value(1))?;
        let pose = if a.value(2).is_none() {
            None
        } else {
            Some(a.expr(c, 2)?)
        };
        expr(f::frame(
            c.core,
            &c.string(&a.value(0), "name")?,
            parent.as_ref(),
            pose.as_ref(),
        ))
    }
);
function!(
    TREE,
    "frame_tree",
    &[varargs("things", Ty::Basic)],
    Any,
    |c, a| Ok(tree_value(f::frame_tree(c.core, &a.varargs_exprs(c)?)?))
);
member!(ORIGIN, "origin", &[SELF], Basic, |c, a| expr(f::origin(
    c.core,
    &a.expr(c, 0)?
)));
member!(X_AXIS, "x_axis", &[SELF], Basic, |c, a| expr(f::axis(
    c.core,
    &a.expr(c, 0)?,
    0
)));
member!(Y_AXIS, "y_axis", &[SELF], Basic, |c, a| expr(f::axis(
    c.core,
    &a.expr(c, 0)?,
    1
)));
member!(Z_AXIS, "z_axis", &[SELF], Basic, |c, a| expr(f::axis(
    c.core,
    &a.expr(c, 0)?,
    2
)));
member!(AXIS, "axis", &[SELF, pos("i", Ty::Int)], Basic, |c, a| {
    let i = usize::try_from(c.index(&a.value(1), "i")?)
        .map_err(|_| Error::Index("frame axis must be indexed 0, 1 or 2".into()))?;
    expr(f::axis(c.core, &a.expr(c, 0)?, i))
});
member!(
    POSE_IN,
    "pose_in",
    &[SELF, pos("other", Ty::Basic)],
    Basic,
    |c, a| expr(f::pose_in(c.core, &a.expr(c, 0)?, &a.expr(c, 1)?))
);
member!(PARENT, "parent", &[SELF], Any, |c, a| Ok(f::parent(
    &a.expr(c, 0)?
)?
.cloned()
.map_or(Value::None, Value::Expr)));
member!(ANCESTORS, "ancestors", &[SELF], Any, |c, a| Ok(tuple(
    f::ancestors(&a.expr(c, 0)?)?
)));

crate::register_ops! { WORLD, FRAME, TREE, ORIGIN, X_AXIS, Y_AXIS, Z_AXIS, AXIS, POSE_IN, PARENT, ANCESTORS }
