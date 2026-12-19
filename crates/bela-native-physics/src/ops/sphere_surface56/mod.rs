//! Sphere surface membership through live geometry/scalar protocols.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value, raw_ops};
const HOME: &str = "sympy.physics.mechanics.wrapping_geometry";
fn surface(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let method = attr::get(c, &a.value(1), "pos_from")?;
    let center = attr::get(c, &a.value(0), "point")?;
    let vector = base::construct(c, &method, vec![center], vec![])?;
    let class = base::global_value(
        c,
        HOME,
        "Vector",
        Value::Class("sympy.physics.vector.vector.Vector".into()),
    )?;
    let squared = if c.host.instance_of(&vector, &class)? {
        let dot = base::global_value(c, HOME, "dot", Value::Builtin("_sphere_dot56"))?;
        if matches!(dot, Value::Builtin("_sphere_dot56")) {
            // The same object has already passed the source Vector check.
            attr::call(c, &vector, "dot", vec![vector.clone()])?
        } else {
            base::construct(c, &dot, vec![vector.clone(), vector], vec![])?
        }
    } else {
        raw_ops::square(c, &vector)?
    };
    let eq = base::global_value(c, HOME, "Eq", Value::Builtin("_sphere_eq56"))?;
    let radius = attr::get(c, &a.value(0), "radius")?;
    let radius_squared = raw_ops::square(c, &radius)?;
    let equality = if matches!(eq, Value::Builtin("_sphere_eq56")) {
        Value::Expr(c.core.relational(
            bela_core::Compound::Equality,
            &c.sympify_expr(&squared)?,
            &c.sympify_expr(&radius_squared)?,
        )?)
    } else {
        base::construct(c, &eq, vec![squared, radius_squared], vec![])?
    };
    c.host.rich_compare("==", &equality, &Value::Bool(true))
}
pub static SURFACE: Op = Op::method(
    "WrappingSphere.point_on_surface",
    "sympy.physics.mechanics.wrapping_geometry.WrappingSphere.point_on_surface",
    "WrappingSphere",
    &[pos("self", Ty::Any), pos("point", Ty::Any)],
    Ty::Any,
    surface,
)
.borrow_objects();
crate::register_ops! {SURFACE}
