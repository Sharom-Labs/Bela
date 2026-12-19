//! Cylinder surface projection composed from existing scalar/vector protocols.
use bela_native_matrix_support::MatrixHost as _;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
#[allow(unused_imports)]
use bela_matrix::prelude::*;
const HOME: &str = "sympy.physics.mechanics.wrapping_geometry";
/// Only canonical C matrices: never intercept a hosted vector's numeric slots.
fn native_matrix(c: &Ctx<'_>, value: &Value) -> Result<Option<bela_core::matrix_data::Matrix>> {
    if !c.host.exports_containers()
        && let Value::Expr(e) = value
        && bela_matrices::expressions::class(e)
            == Some(bela_matrices::expressions::MatClass::ImmutableDenseMatrix)
    {
        return c.host.matrix(value).map(Some);
    }
    Ok(None)
}
/// Existing primitive matrix algorithms implement the source projection slots.
fn binary(c: &Ctx<'_>, op: Arith, left: &Value, right: &Value) -> Result<Value> {
    let result = match (op, native_matrix(c, left)?, native_matrix(c, right)?) {
        (Arith::Mul, None, Some(matrix)) => Some(c.core.matrix_scalar_mul(
            &matrix,
            &c.sympify_expr(left)?,
            true,
        )),
        (Arith::Sub, Some(left), Some(right)) => {
            if left.rows != right.rows || left.cols != right.cols {
                return Err(crate::error::transport(
                    bela_core::matrix_data::MatrixError::Shape(format!(
                        "Matrix size mismatch: ({}, {}) + ({}, {}).",
                        left.rows, left.cols, right.rows, right.cols
                    )),
                ));
            }
            Some(c.core.matrix_sub(&left, &right))
        }
        _ => None,
    };
    match result {
        Some(matrix) => Ok(Value::Expr(bela_core::matrix_node::from_matrix(
            c.core, &matrix,
        ))),
        None => raw_ops::binary(c, op, left, right),
    }
}
/// Native explicit matrices use the existing matrix-power algorithm, not scalar Pow.
fn square(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(e) = value
        && bela_matrices::expressions::class(e)
            == Some(bela_matrices::expressions::MatClass::ImmutableDenseMatrix)
    {
        let matrix = c.host.matrix(value)?;
        let matrix = c.core.matrix_pow(
            &matrix,
            &bela_core::Integer::from(2),
            bela_matrix::PowMethod::Auto,
        )?;
        return Ok(Value::Expr(bela_core::matrix_node::from_matrix(
            c.core, &matrix,
        )));
    }
    raw_ops::square(c, value)
}
fn surface(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let sphere = a.value(0);
    let position = attr::get(c, &a.value(1), "pos_from")?;
    let center = attr::get(c, &sphere, "point")?;
    let relative = base::construct(c, &position, vec![center], vec![])?;
    let dot = attr::get(c, &relative, "dot")?;
    let axis = attr::get(c, &sphere, "axis")?;
    let projection = base::construct(c, &dot, vec![axis], vec![])?;
    let axis = attr::get(c, &sphere, "axis")?;
    let parallel = binary(c, Arith::Mul, &projection, &axis)?;
    let vector = binary(c, Arith::Sub, &relative, &parallel)?;
    let class = base::global_value(
        c,
        HOME,
        "Vector",
        Value::Class("sympy.physics.vector.vector.Vector".into()),
    )?;
    let squared = if c.host.instance_of(&vector, &class)? {
        let dot = base::global_value(c, HOME, "dot", Value::Builtin("_cylinder_dot64"))?;
        if matches!(dot, Value::Builtin("_cylinder_dot64")) {
            attr::call(c, &vector, "dot", vec![vector.clone()])?
        } else {
            base::construct(c, &dot, vec![vector.clone(), vector], vec![])?
        }
    } else {
        square(c, &vector)?
    };
    // Python captures the outer Eq callable before evaluating its arguments.
    let equality = base::global_value(c, HOME, "Eq", Value::Builtin("_cylinder_eq64"))?;
    let simplify = base::global_value(c, HOME, "trigsimp", Value::Builtin("_cylinder_trig64"))?;
    let squared = if matches!(simplify, Value::Builtin("_cylinder_trig64")) {
        let op = &super::simplify::TRIGSIMP;
        op.run(
            c,
            &crate::bind(op, vec![squared], Vec::<(String, Value)>::new())?,
        )?
    } else {
        base::construct(c, &simplify, vec![squared], vec![])?
    };
    let radius = square(c, &attr::get(c, &sphere, "radius")?)?;
    let equality = if matches!(equality, Value::Builtin("_cylinder_eq64")) {
        Value::Expr(c.core.relational(
            bela_core::Compound::Equality,
            &c.sympify_expr(&squared)?,
            &c.sympify_expr(&radius)?,
        )?)
    } else {
        base::construct(c, &equality, vec![squared, radius], vec![])?
    };
    c.host.rich_compare("==", &equality, &Value::Bool(true))
}
pub static SURFACE: Op = Op::method(
    "WrappingCylinder.point_on_surface",
    "sympy.physics.mechanics.wrapping_geometry.WrappingCylinder.point_on_surface",
    "WrappingCylinder",
    &[pos("self", Ty::Any), pos("point", Ty::Any)],
    Ty::Any,
    surface,
)
.borrow_objects();
crate::register_ops! {SURFACE}
