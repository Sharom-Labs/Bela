//! Oriented cylindrical geodesic tangents over existing live geometry protocols.
use super::cylinder_geodesic66::{call, method, position};
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
use bela_vector::prelude::BasisArithContext as _;
#[allow(unused_imports)]
use bela_vector::prelude::*;
const HOME: &str = "sympy.physics.mechanics.wrapping_geometry";
/// Canonical Vec3 arithmetic uses its existing family kernels. The primitive
/// operand proof retains runtime overrides; physics-vector slots stay live.
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    let vector = |v: &Value| -> Result<bool> {
        Ok(c.host
            .basic_expr(v)?
            .is_some_and(|e| bela_vector::is_vector(&e)))
    };
    if vector(a)? || vector(b)? {
        let (left, right) = match op {
            Arith::Add => ("__add__", "__radd__"),
            Arith::Sub => ("__sub__", "__rsub__"),
            Arith::Mul => ("__mul__", "__rmul__"),
        };
        if let (Some(x), Some(y)) = (
            raw_ops::operand(c, a, left)?,
            raw_ops::operand(c, b, right)?,
        ) {
            let (x, y) = (c.sympify_expr(&x)?, c.sympify_expr(&y)?);
            return Ok(Value::Expr(match op {
                Arith::Add => c.core.vec_py_add(&x, &y)?,
                Arith::Sub => c.core.vec_py_sub(&x, &y)?,
                Arith::Mul => c.core.vec_py_mul(&x, &y)?,
            }));
        }
    }
    raw_ops::binary(c, op, a, b)
}
fn negate(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if c.host
        .basic_expr(v)?
        .is_some_and(|e| bela_vector::is_vector(&e))
        && let Some(Value::Expr(e)) = raw_ops::operand(c, v, "__neg__")?
    {
        return Ok(Value::Expr(c.core.vec_py_neg(&e)?));
    }
    raw_ops::negate(c, v)
}
fn equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    c.truthy(&c.host.rich_compare("==", a, b)?)
}
fn parallel(c: &Ctx<'_>, vector: &Value, cylinder: &Value) -> Result<Value> {
    let dot = method(c, vector, "dot")?;
    let axis = attr::get(c, cylinder, "axis")?;
    let component = base::construct(c, &dot, vec![axis], vec![])?;
    let axis = attr::get(c, cylinder, "axis")?;
    binary(c, Arith::Mul, &component, &axis)
}
fn perpendicular(c: &Ctx<'_>, cylinder: &Value, normal: &Value) -> Result<Value> {
    let axis = attr::get(c, cylinder, "axis")?;
    let crossed = call(c, &axis, "cross", vec![normal.clone()])?;
    call(c, &crossed, "normalize", vec![])
}
fn zero(c: &Ctx<'_>) -> Result<Option<Value>> {
    if !c.host.exports_containers() {
        // A source physics zero is not a canonical Vec3 zero. It remains an
        // internal constant: adding it to a canonical vector must fail exactly
        // where Source fails, after the length/position/scalar computations.
        // No nominal physics-vector owner or transport is manufactured here.
        return Ok(None);
    }
    let vector = base::global_value(
        c,
        HOME,
        "Vector",
        Value::Class("sympy.physics.vector.vector.Vector".into()),
    )?;
    Ok(Some(base::construct(
        c,
        &vector,
        vec![Value::int(0)],
        vec![],
    )?))
}
fn tangent(
    c: &Ctx<'_>,
    cylinder: &Value,
    arc: &Value,
    perpendicular: &Option<Value>,
    length: &Value,
    op: Arith,
) -> Result<Value> {
    let planar = if let Some(perpendicular) = perpendicular {
        Some(binary(c, Arith::Mul, arc, perpendicular)?)
    } else {
        None
    };
    let axis = attr::get(c, cylinder, "axis")?;
    let axial = binary(c, Arith::Mul, length, &axis)?;
    let Some(planar) = planar else {
        return Err(Error::Type("A Vector must be supplied".into()).into());
    };
    let sum = binary(c, op, &planar, &axial)?;
    call(c, &sum, "normalize", vec![])
}
fn ends(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cylinder = a.value(0);
    let first = a.value(1);
    let second = a.value(2);
    let first_position = position(c, &first, &cylinder)?;
    let second_position = position(c, &second, &cylinder)?;
    if equal(c, &first_position, &second_position)? {
        let first = c.host.format_object(&first)?;
        let second = c.host.format_object(&second)?;
        return Err(Error::InvalidArgument(format!("Cannot compute geodesic end vectors for coincident points {first} and {second} as no geodesic exists.")).into());
    }
    let first_parallel = parallel(c, &first_position, &cylinder)?;
    let second_parallel = parallel(c, &second_position, &cylinder)?;
    let first_normal = binary(c, Arith::Sub, &first_position, &first_parallel)?;
    let second_normal = binary(c, Arith::Sub, &second_position, &second_parallel)?;
    let (first_perpendicular, second_perpendicular) = if equal(c, &first_normal, &second_normal)? {
        (zero(c)?, zero(c)?)
    } else {
        let first = perpendicular(c, &cylinder, &first_normal)?;
        let second = negate(c, &perpendicular(c, &cylinder, &second_normal)?)?;
        (Some(first), Some(second))
    };
    let geodesic = attr::call(
        c,
        &cylinder,
        "geodesic_length",
        vec![first.clone(), second.clone()],
    )?;
    let relative = attr::call(c, &second, "pos_from", vec![first])?;
    let dot = method(c, &relative, "dot")?;
    let axis = attr::get(c, &cylinder, "axis")?;
    let axial = base::construct(c, &dot, vec![axis], vec![])?;
    let sqrt = base::global_value(c, HOME, "sqrt", Value::Builtin("_cylinder_ends_sqrt70"))?;
    let squared_length = raw_ops::square(c, &geodesic)?;
    let squared_axial = raw_ops::square(c, &axial)?;
    let squared_arc = raw_ops::binary(c, Arith::Sub, &squared_length, &squared_axial)?;
    let arc = if matches!(sqrt, Value::Builtin("_cylinder_ends_sqrt70")) {
        Value::Expr(c.core.sqrt(&c.sympify_expr(&squared_arc)?)?)
    } else {
        base::construct(c, &sqrt, vec![squared_arc], vec![])?
    };
    let first = tangent(c, &cylinder, &arc, &first_perpendicular, &axial, Arith::Add)?;
    let second = tangent(
        c,
        &cylinder,
        &arc,
        &second_perpendicular,
        &axial,
        Arith::Sub,
    )?;
    Ok(Value::Tuple(vec![first, second]))
}
pub static ENDS: Op = Op::method(
    "WrappingCylinder.geodesic_end_vectors",
    "sympy.physics.mechanics.wrapping_geometry.WrappingCylinder.geodesic_end_vectors",
    "WrappingCylinder",
    &[
        pos("self", Ty::Any),
        pos("point_1", Ty::Any),
        pos("point_2", Ty::Any),
    ],
    Ty::Any,
    ends,
)
.borrow_objects();
crate::register_ops! {ENDS}
