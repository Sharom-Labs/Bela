//! Live mutable wrapping-geometry records.
use crate::object::attr;
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::op::{Op, Ty, pos};
use crate::ops::wrapping_base9::CLASS as BASE;
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
fn set_radius(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    attr::set(c, this, "_radius", value)
}
fn set_point(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    attr::set(c, this, "_point", value)
}
fn set_axis(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    let normalized = attr::call(c, &value, "normalize", vec![])?;
    attr::set(c, this, "_axis", normalized)
}
fn init(c: &Ctx<'_>, a: &Args, cylinder: bool) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "radius", a.value(1))?;
    attr::set(c, &this, "point", a.value(2))?;
    if cylinder {
        attr::set(c, &this, "axis", a.value(3))?;
    }
    Ok(Value::None)
}
fn repr(c: &Ctx<'_>, a: &Args, cylinder: bool) -> Result<Value> {
    let this = a.value(0);
    let class = attr::get(c, &this, "__class__")?;
    let name = c.string(&attr::get(c, &class, "__name__")?, "__name__")?;
    let radius = attr::get(c, &this, "radius")?;
    let point = attr::get(c, &this, "point")?;
    let radius = c.host.display_object(&radius)?;
    let point = c.host.display_object(&point)?;
    let mut text = format!("{name}(radius={radius}, point={point}");
    if cylinder {
        text.push_str(&format!(
            ", axis={}",
            c.host.display_object(&attr::get(c, &this, "axis")?)?
        ));
    }
    text.push(')');
    Ok(Value::str(&text))
}
pub static SPHERE_INIT: Op = Op::method(
    "WrappingSphere.__init__",
    "sympy.physics.mechanics.wrapping_geometry.WrappingSphere.__init__",
    "WrappingSphere",
    &[
        pos("self", Ty::Any),
        pos("radius", Ty::Any),
        pos("point", Ty::Any),
    ],
    Ty::Any,
    |c, a| init(c, a, false),
)
.borrow_objects();
pub static CYLINDER_INIT: Op = Op::method(
    "WrappingCylinder.__init__",
    "sympy.physics.mechanics.wrapping_geometry.WrappingCylinder.__init__",
    "WrappingCylinder",
    &[
        pos("self", Ty::Any),
        pos("radius", Ty::Any),
        pos("point", Ty::Any),
        pos("axis", Ty::Any),
    ],
    Ty::Any,
    |c, a| init(c, a, true),
)
.borrow_objects();
pub static SPHERE_REPR: Op = Op::method(
    "WrappingSphere.__repr__",
    "sympy.physics.mechanics.wrapping_geometry.WrappingSphere.__repr__",
    "WrappingSphere",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| repr(c, a, false),
)
.borrow_objects();
pub static CYLINDER_REPR: Op = Op::method(
    "WrappingCylinder.__repr__",
    "sympy.physics.mechanics.wrapping_geometry.WrappingCylinder.__repr__",
    "WrappingCylinder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| repr(c, a, true),
)
.borrow_objects();
pub static SET: Op = Op::function(
    "_slim_ph5_wrap_set",
    "sympy_bela._runtime._slim_ph5_wrap_set",
    &[
        pos("self", Ty::Any),
        pos("value", Ty::Any),
        pos("name", Ty::Str),
    ],
    Ty::Any,
    |c, a| {
        match c.string(&a.value(2), "name")?.as_str() {
            "radius" => set_radius(c, &a.value(0), a.value(1))?,
            "point" => set_point(c, &a.value(0), a.value(1))?,
            "axis" => set_axis(c, &a.value(0), a.value(1))?,
            _ => {
                return Err(
                    Error::InvalidArgument("unknown wrapping geometry field".into()).into(),
                );
            }
        }
        Ok(Value::None)
    },
)
.borrow_objects();
macro_rules! prop {
    ($name:literal,$raw:literal,$setter:ident) => {
        Property {
            name: $name,
            get: |c, v| attr::get(c, v, $raw),
            set: Some($setter),
        }
    };
}
pub static SPHERE: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.wrapping_geometry.WrappingSphere",
    name: "WrappingSphere",
    module: "sympy.physics.mechanics.wrapping_geometry",
    methods: &[&SPHERE_INIT, &SPHERE_REPR],
    properties: &[
        prop!("radius", "_radius", set_radius),
        prop!("point", "_point", set_point),
    ],
};
pub static CYLINDER: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.wrapping_geometry.WrappingCylinder",
    name: "WrappingCylinder",
    module: "sympy.physics.mechanics.wrapping_geometry",
    methods: &[&CYLINDER_INIT, &CYLINDER_REPR],
    properties: &[
        prop!("radius", "_radius", set_radius),
        prop!("point", "_point", set_point),
        prop!("axis", "_axis", set_axis),
    ],
};
static SPHERE_SHAPE: Shape = Shape {
    class: &SPHERE,
    mro: &[&BASE],
    layout: Layout::Dict,
};
static CYLINDER_SHAPE: Shape = Shape {
    class: &CYLINDER,
    mro: &[&BASE],
    layout: Layout::Dict,
};
static SPHERE_ATTRS: ClassAttrs = ClassAttrs {
    class: &SPHERE,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
static CYLINDER_ATTRS: ClassAttrs = ClassAttrs {
    class: &CYLINDER,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
crate::register_ops! { SPHERE_INIT,CYLINDER_INIT,SPHERE_REPR,CYLINDER_REPR,SET, }
crate::register_classes! { SPHERE,CYLINDER, }
crate::register_shapes! { SPHERE_SHAPE,CYLINDER_SHAPE, }
crate::register_class_attrs! { SPHERE_ATTRS,CYLINDER_ATTRS, }
