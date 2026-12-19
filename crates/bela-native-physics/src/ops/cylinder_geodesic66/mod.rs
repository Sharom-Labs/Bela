//! Cylinder geodesic length over the existing point/vector arithmetic protocols.
use crate::object::{attr, base, callable};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
const HOME: &str = "sympy.physics.mechanics.wrapping_geometry";
/// Compose the already shared canonical Vec3 operations in standalone C.
/// Hosted methods still use their actual descriptor, including user overrides.
pub fn method(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(expr) = value
        && bela_vector::is_vector(expr)
    {
        let op = match name {
            "dot" => &super::vector5::DOT,
            "cross" => &super::vector5::VECTOR_CROSS,
            "normalize" => &super::vector5::VECTOR_NORMALIZE,
            "magnitude" => &super::vector5::VECTOR_MAGNITUDE,
            _ => unreachable!("specific vector projection"),
        };
        return Ok(callable::bound(value.clone(), op));
    }
    attr::get(c, value, name)
}
pub fn call(c: &Ctx<'_>, value: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    let method = method(c, value, name)?;
    base::construct(c, &method, args, vec![])
}
pub fn position(c: &Ctx<'_>, point: &Value, cylinder: &Value) -> Result<Value> {
    let method = attr::get(c, point, "pos_from")?;
    let center = attr::get(c, cylinder, "point")?;
    base::construct(c, &method, vec![center], vec![])
}
fn perpendicular(c: &Ctx<'_>, point: &Value, cylinder: &Value) -> Result<Value> {
    let relative = position(c, point, cylinder)?;
    let dot = method(c, &relative, "dot")?;
    let axis = attr::get(c, cylinder, "axis")?;
    let projection = base::construct(c, &dot, vec![axis], vec![])?;
    let axis = attr::get(c, cylinder, "axis")?;
    let parallel = raw_ops::binary(c, Arith::Mul, &projection, &axis)?;
    let normal = raw_ops::binary(c, Arith::Sub, &relative, &parallel)?;
    call(c, &normal, "normalize", vec![])
}
fn length(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cylinder = a.value(0);
    let first = a.value(1);
    let second = a.value(2);
    for point in [&first, &second] {
        let surface = attr::call(c, &cylinder, "point_on_surface", vec![point.clone()])?;
        if !c.truthy(&surface)? {
            let name = c.host.format_object(point)?;
            let relative = position(c, point, &cylinder)?;
            let magnitude = call(c, &relative, "magnitude", vec![])?;
            let magnitude = c.host.format_object(&magnitude)?;
            let center = c.host.format_object(&attr::get(c, &cylinder, "point")?)?;
            let owner = c.host.format_object(&cylinder)?;
            let radius = c.host.format_object(&attr::get(c, &cylinder, "radius")?)?;
            let axis = c.host.format_object(&attr::get(c, &cylinder, "axis")?)?;
            return Err(Error::InvalidArgument(format!("Geodesic length cannot be calculated as point {name} with radius {magnitude} from the cylinder's center {center} does not lie on the surface of {owner} with radius {radius} and axis {axis}.")).into());
        }
    }
    let relative = attr::call(c, &second, "pos_from", vec![first.clone()])?;
    let dot = method(c, &relative, "dot")?;
    let axis = attr::get(c, &cylinder, "axis")?;
    let parallel = base::construct(c, &dot, vec![axis], vec![])?;
    let first_normal = perpendicular(c, &first, &cylinder)?;
    let second_normal = perpendicular(c, &second, &cylinder)?;
    // Capture each outer callable before evaluating its source argument.
    let directional = base::global_value(
        c,
        HOME,
        "_directional_atan",
        Value::Builtin("_directional_atan"),
    )?;
    let cancel = base::global_value(c, HOME, "cancel", Value::Builtin("cancel"))?;
    let cross = call(c, &first_normal, "cross", vec![second_normal.clone()])?;
    let dot = method(c, &cross, "dot")?;
    let axis = attr::get(c, &cylinder, "axis")?;
    let numerator = base::construct(c, &dot, vec![axis], vec![])?;
    let numerator = base::construct(c, &cancel, vec![numerator], vec![])?;
    let cancel = base::global_value(c, HOME, "cancel", Value::Builtin("cancel"))?;
    let denominator = call(c, &first_normal, "dot", vec![second_normal])?;
    let denominator = base::construct(c, &cancel, vec![denominator], vec![])?;
    let angle = base::construct(c, &directional, vec![numerator, denominator], vec![])?;
    let radius = attr::get(c, &cylinder, "radius")?;
    let arc = raw_ops::binary(c, Arith::Mul, &radius, &angle)?;
    let sqrt = base::global_value(c, HOME, "sqrt", Value::Builtin("_cylinder_sqrt66"))?;
    let parallel = raw_ops::square(c, &parallel)?;
    let planar = raw_ops::square(c, &arc)?;
    let squared = raw_ops::binary(c, Arith::Add, &parallel, &planar)?;
    if matches!(sqrt, Value::Builtin("_cylinder_sqrt66")) {
        return Ok(Value::Expr(c.core.sqrt(&c.sympify_expr(&squared)?)?));
    }
    base::construct(c, &sqrt, vec![squared], vec![])
}
pub static LENGTH: Op = Op::method(
    "WrappingCylinder.geodesic_length",
    "sympy.physics.mechanics.wrapping_geometry.WrappingCylinder.geodesic_length",
    "WrappingCylinder",
    &[
        pos("self", Ty::Any),
        pos("point_1", Ty::Any),
        pos("point_2", Ty::Any),
    ],
    Ty::Any,
    length,
)
.borrow_objects();
crate::register_ops! {LENGTH}
