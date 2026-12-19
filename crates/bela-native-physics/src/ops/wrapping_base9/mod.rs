//! Abstract geometry interface; concrete geodesic algorithms stay unchanged.
use crate::object::{
    attr,
    class::{ClassAttrs, ClassSpec, Property},
};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static SURFACE: Op = Op::method(
    "WrappingGeometryBase.point_on_surface",
    "sympy.physics.mechanics.wrapping_geometry.WrappingGeometryBase.point_on_surface",
    "WrappingGeometryBase",
    &[pos("self", Ty::Any), pos("point", Ty::Any)],
    Ty::Any,
    pass,
)
.borrow_objects();
pub static LENGTH: Op = Op::method(
    "WrappingGeometryBase.geodesic_length",
    "sympy.physics.mechanics.wrapping_geometry.WrappingGeometryBase.geodesic_length",
    "WrappingGeometryBase",
    &[
        pos("self", Ty::Any),
        pos("point_1", Ty::Any),
        pos("point_2", Ty::Any),
    ],
    Ty::Any,
    pass,
)
.borrow_objects();
pub static ENDS: Op = Op::method(
    "WrappingGeometryBase.geodesic_end_vectors",
    "sympy.physics.mechanics.wrapping_geometry.WrappingGeometryBase.geodesic_end_vectors",
    "WrappingGeometryBase",
    &[
        pos("self", Ty::Any),
        pos("point_1", Ty::Any),
        pos("point_2", Ty::Any),
    ],
    Ty::Any,
    pass,
)
.borrow_objects();
pub static REPR: Op = Op::method(
    "WrappingGeometryBase.__repr__",
    "sympy.physics.mechanics.wrapping_geometry.WrappingGeometryBase.__repr__",
    "WrappingGeometryBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let cls = attr::get(c, &a.value(0), "__class__")?;
        let name = attr::get(c, &cls, "__name__")?;
        Ok(Value::str(&format!("{}()", c.host.format_object(&name)?)))
    },
)
.borrow_objects();
pub fn pass(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Ok(Value::None)
}
pub fn point(_: &Ctx<'_>, _: &Value) -> Result<Value> {
    Ok(Value::None)
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.wrapping_geometry.WrappingGeometryBase",
    name: "WrappingGeometryBase",
    module: "sympy.physics.mechanics.wrapping_geometry",
    properties: &[Property {
        name: "point",
        get: point,
        set: None,
    }],
    methods: &[&SURFACE, &LENGTH, &ENDS, &REPR],
};
pub static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("__abstractmethods__", || {
        Value::FrozenSet(
            [
                "point",
                "point_on_surface",
                "geodesic_length",
                "geodesic_end_vectors",
            ]
            .map(Value::str)
            .to_vec(),
        )
    })],
};
crate::register_ops! { SURFACE, LENGTH, ENDS, REPR, }
crate::register_classes! { CLASS, }
crate::register_class_attrs! { ATTRS, }
