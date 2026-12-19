//! Rotation matrix elements with live class D, angle descriptors and delta.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_physics::quantum::QArg;
use bela_physics::quantum::QRole;
use bela_physics::quantum::registry;
const HOME: &str = "sympy.physics.quantum.spin";
fn element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if !c.host.exports_containers()
        && let Value::Expr(expr) = &this
        && let bela_core::Node::Opaque(class, _) = expr.node()
        && registry::builtin(QRole::Rotation).as_ref() == Some(class)
    {
        let values = (1..5)
            .map(|i| c.sympify_expr(&a.value(i)).map(QArg::Expr))
            .collect::<Result<Vec<QArg>>>()?;
        let value = c
            .core
            .q_native_method(expr, "matrix_element", &values, &Default::default())
            .expect("canonical Rotation matrix element")?;
        return super::quantum::value(value);
    }
    // The immutable builtin None type cannot define D; do not mistake its
    // default C class-constructor view for a callable method-bearing class.
    if !c.host.exports_containers() && matches!(this, Value::None) {
        return Err(bela_core::Error::Attribute(
            "type object 'NoneType' has no attribute 'D'".into(),
        )
        .into());
    }
    let class = attr::get(c, &this, "__class__")?;
    let function = attr::get(c, &class, "D")?;
    let alpha = attr::get(c, &this, "alpha")?;
    let beta = attr::get(c, &this, "beta")?;
    let gamma = attr::get(c, &this, "gamma")?;
    let result = base::construct(
        c,
        &function,
        vec![a.value(3), a.value(2), a.value(4), alpha, beta, gamma],
        vec![],
    )?;
    let delta = base::global_value(
        c,
        HOME,
        "KroneckerDelta",
        Value::Builtin("_rotation_delta88"),
    )?;
    let delta = if matches!(delta, Value::Builtin("_rotation_delta88")) {
        Value::Expr(c.core.func(
            bela_core::Func::KroneckerDelta,
            &[c.sympify_expr(&a.value(1))?, c.sympify_expr(&a.value(3))?],
        )?)
    } else {
        base::construct(c, &delta, vec![a.value(1), a.value(3)], vec![])?
    };
    if let Some(value) = c.host.inplace_operator("*", &result, &delta)? {
        return Ok(value);
    }
    crate::raw_ops::binary(c, crate::Arith::Mul, &result, &delta)
}
pub static ROTATION_MATRIX_ELEMENT: Op = Op::method(
    "Rotation.matrix_element",
    "sympy.physics.quantum.spin.Rotation.matrix_element",
    "Rotation",
    &[
        pos("self", Ty::Any),
        pos("j", Ty::Any),
        pos("m", Ty::Any),
        pos("jp", Ty::Any),
        pos("mp", Ty::Any),
    ],
    Ty::Any,
    element,
)
.borrow_objects();
crate::register_ops! { ROTATION_MATRIX_ELEMENT }
