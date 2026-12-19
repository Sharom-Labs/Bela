//! Sphere geodesics over live point/vector protocols, without a nominal owner model.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
const HOME: &str = "sympy.physics.mechanics.wrapping_geometry";
/// Source looks up pos_from before evaluating the center property.
fn position(c: &Ctx<'_>, point: &Value, sphere: &Value) -> Result<Value> {
    let method = attr::get(c, point, "pos_from")?;
    let center = attr::get(c, sphere, "point")?;
    base::construct(c, &method, vec![center], vec![])
}
fn length(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let sphere = a.value(0);
    let first = a.value(1);
    let second = a.value(2);
    for point in [&first, &second] {
        let surface = attr::call(c, &sphere, "point_on_surface", vec![point.clone()])?;
        if !c.truthy(&surface)? {
            // Each f-string field is evaluated and formatted before the next.
            let name = c.host.format_object(point)?;
            let vector = position(c, point, &sphere)?;
            let magnitude = attr::call(c, &vector, "magnitude", vec![])?;
            let magnitude = c.host.format_object(&magnitude)?;
            let center = c.host.format_object(&attr::get(c, &sphere, "point")?)?;
            let owner = c.host.format_object(&sphere)?;
            let radius = c.host.format_object(&attr::get(c, &sphere, "radius")?)?;
            return Err(Error::InvalidArgument(format!("Geodesic length cannot be calculated as point {name} with radius {magnitude} from the sphere's center {center} does not lie on the surface of {owner} with radius {radius}.")).into());
        }
    }
    let first = attr::call(c, &position(c, &first, &sphere)?, "normalize", vec![])?;
    let second = attr::call(c, &position(c, &second, &sphere)?, "normalize", vec![])?;
    let acos = base::global_value(c, HOME, "acos", Value::Builtin("_sphere_acos63"))?;
    let dot = attr::call(c, &second, "dot", vec![first])?;
    let angle = if matches!(acos, Value::Builtin("_sphere_acos63")) {
        Value::Expr(
            c.core
                .func(bela_core::Func::Acos, &[c.sympify_expr(&dot)?])?,
        )
    } else {
        base::construct(c, &acos, vec![dot], vec![])?
    };
    raw_ops::binary(c, Arith::Mul, &attr::get(c, &sphere, "radius")?, &angle)
}
/// Bind the outer cross method before evaluating its point-position argument.
fn tangent(c: &Ctx<'_>, vector: &Value, other: &Value, point: &Value) -> Result<Value> {
    let cross = attr::get(c, vector, "cross")?;
    let chord = attr::call(c, other, "pos_from", vec![point.clone()])?;
    let normal = base::construct(c, &cross, vec![chord], vec![])?;
    let tangent = attr::call(c, &normal, "cross", vec![vector.clone()])?;
    attr::call(c, &tangent, "normalize", vec![])
}
fn ends(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let sphere = a.value(0);
    let first = a.value(1);
    let second = a.value(2);
    let center = attr::get(c, &sphere, "point")?;
    let first_vector = attr::call(c, &first, "pos_from", vec![center.clone()])?;
    let second_vector = attr::call(c, &second, "pos_from", vec![center])?;
    let cross = attr::call(c, &first_vector, "cross", vec![second_vector.clone()])?;
    if c.truthy(&c.host.rich_compare("==", &cross, &Value::int(0))?)? {
        let first = c.host.format_object(&first)?;
        let second = c.host.format_object(&second)?;
        let sphere = c.host.format_object(&sphere)?;
        return Err(Error::InvalidArgument(format!("Can't compute geodesic end vectors for the pair of points {first} and {second} on a sphere {sphere} as they are diametrically opposed, thus the geodesic is not defined.")).into());
    }
    let first_end = tangent(c, &first_vector, &second, &first)?;
    let second_end = tangent(c, &second_vector, &first, &second)?;
    Ok(Value::Tuple(vec![first_end, second_end]))
}
pub static LENGTH: Op = Op::method(
    "WrappingSphere.geodesic_length",
    "sympy.physics.mechanics.wrapping_geometry.WrappingSphere.geodesic_length",
    "WrappingSphere",
    &[
        pos("self", Ty::Any),
        pos("point_1", Ty::Any),
        pos("point_2", Ty::Any),
    ],
    Ty::Any,
    length,
)
.borrow_objects();
pub static ENDS: Op = Op::method(
    "WrappingSphere.geodesic_end_vectors",
    "sympy.physics.mechanics.wrapping_geometry.WrappingSphere.geodesic_end_vectors",
    "WrappingSphere",
    &[
        pos("self", Ty::Any),
        pos("point_1", Ty::Any),
        pos("point_2", Ty::Any),
    ],
    Ty::Any,
    ends,
)
.borrow_objects();
crate::register_ops! {LENGTH, ENDS}
