//! In-place regular-polygon rotation over owned or retained receiver state.
#[allow(unused_imports)]
use bela_geometry::prelude::*;
use crate::object::class::{ClassSpec, Layout, Property, Shape};
use crate::object::{attr, instance};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

pub static REGULARPOLYGON_SPIN: Op = Op::method(
    "RegularPolygon.spin",
    "sympy.geometry.polygon.RegularPolygon.spin",
    "RegularPolygon",
    &[pos("self", Ty::Any), pos("angle", Ty::Any)],
    Ty::Any,
    spin,
)
.borrow_objects();

fn spin(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let node = current(c, &a.value(0))?;
    let bound = crate::bind(
        a.op,
        vec![Value::Expr(node), a.value(1)],
        std::iter::empty::<(&str, Value)>(),
    )?;
    let result = super::geometry::invoke(c, &bound, "spin", "first")?;
    attr::set(c, &a.value(0), "_spun", result)?;
    Ok(Value::None)
}
fn current(c: &Ctx<'_>, value: &Value) -> Result<bela_core::Expr> {
    let value = match attr::get(c, value, "_spun") {
        Ok(spun) => spun,
        Err(error) if crate::error::exception_class(&error) == Some("AttributeError") => {
            value.clone()
        }
        Err(error) => return Err(error),
    };
    let node: bela_core::Expr = c.convert(&value)?;
    if bela_geometry::class(&node).is_some() {
        return Ok(node);
    }
    // A portable Basic-backed owner crossing the Python borrowing boundary
    // projects as its canonical class and arguments, not a geometry payload.
    // Rehydrate only this constructor-normalized original; `_spun` above is
    // the live geometry node, so accumulated rotations are never normalized.
    let args = node
        .args()
        .iter()
        .cloned()
        .map(bela_geometry::GArg::Expr)
        .collect::<Vec<_>>();
    Ok(c.core.geom_new("RegularPolygon", &args, &[])?)
}
fn args(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(Value::Tuple(
        current(c, value)?
            .args()
            .iter()
            .cloned()
            .map(Value::Expr)
            .collect(),
    ))
}
fn field(c: &Ctx<'_>, value: &Value, index: usize) -> Result<Value> {
    let node = current(c, value)?;
    Ok(Value::Expr(node.args().get(index).cloned().ok_or_else(
        || Error::Index("tuple index out of range".into()),
    )?))
}
fn center(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    field(c, v, 0)
}
fn radius(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    field(c, v, 1)
}
fn sides(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    field(c, v, 2)
}
fn rotation(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    field(c, v, 3)
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.geometry.polygon.RegularPolygon",
    name: "RegularPolygon",
    module: "sympy.geometry.polygon",
    properties: &[
        Property {
            name: "args",
            get: args,
            set: None,
        },
        Property {
            name: "center",
            get: center,
            set: None,
        },
        Property {
            name: "radius",
            get: radius,
            set: None,
        },
        Property {
            name: "rotation",
            get: rotation,
            set: None,
        },
        Property {
            name: "_center",
            get: center,
            set: None,
        },
        Property {
            name: "_radius",
            get: radius,
            set: None,
        },
        Property {
            name: "_n",
            get: sides,
            set: None,
        },
        Property {
            name: "_rot",
            get: rotation,
            set: None,
        },
    ],
    methods: &[
        &NEW,
        &REGULARPOLYGON_SPIN,
        &super::geometry_regular_tier2::REGULARPOLYGON_ENCLOSES_POINT,
        &super::geometry_regular_tier2::REGULARPOLYGON_REFLECT,
        &super::geometry_regular_tier2::REGULARPOLYGON_ROTATE,
        &super::geometry_regular_tier2::REGULARPOLYGON_SCALE,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::BasicBacked,
};

// C's owned constructor codec uses the existing geometry constructor. The
// source adapter retains its current public constructor and subclass protocol.
pub static NEW: Op = Op::method(
    "_NativeRegularPolygon.__new__",
    "sympy_bela._probes.regular_polygon_new",
    "_NativeRegularPolygon",
    &[
        pos("cls", Ty::Any),
        pos("c", Ty::Any),
        pos("r", Ty::Any),
        pos("n", Ty::Any),
        opt("rot", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    |c, a| {
        let values = (1..5)
            .map(|i| super::geometry::argument(c, &a.value(i)))
            .collect::<Result<Vec<_>>>()?;
        let node = c.core.geom_new("RegularPolygon", &values, &[])?;
        Ok(Value::Shared(
            instance::new_basic(&CLASS, CLASS.identity(), node).object(),
        ))
    },
)
.staticmethod();

crate::register_ops! { REGULARPOLYGON_SPIN, NEW, }
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
