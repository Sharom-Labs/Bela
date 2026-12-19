//! Ring energy with genuine native HBar metadata and live module constants.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_physics::quantum::QRole;
use bela_physics::quantum::registry;
fn energy(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    // HBar is a NumberSymbol, not a labelled QExpr constructor.
    let class = registry::builtin(QRole::HBar).expect("canonical native HBar metadata");
    let canonical = Value::Expr(ctx.core.opaque(&class, &[])?);
    let hbar = ctx
        .host
        .module_value("sympy.physics.pring", "hbar", canonical)?;
    let n = ctx.sympify_expr(&a.value(0))?;
    let m = ctx.sympify_expr(&a.value(1))?;
    let r = ctx.sympify_expr(&a.value(2))?;
    let hbar = ctx.sympify_expr(&hbar)?;
    Ok(Value::Expr(ctx.core.pring_energy(&n, &m, &r, &hbar)?))
}
pub static ENERGY: Op = Op::function(
    "energy",
    "sympy.physics.pring.energy",
    &[pos("n", Ty::Any), pos("m", Ty::Any), pos("r", Ty::Any)],
    Ty::Any,
    energy,
);
