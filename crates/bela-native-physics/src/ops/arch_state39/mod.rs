//! Arch support and crown changes through live attribute/index protocols.
use crate::object::{attr, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
fn supports(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    for (index, field) in [(1, "_left_support"), (2, "_right_support")] {
        let input = a.value(index);
        if !matches!(input, Value::None) {
            let x = slot::get_item(c, &input, &Value::int(0))?;
            let y = slot::get_item(c, &input, &Value::int(1))?;
            attr::set(c, &this, field, Value::Tuple(vec![x, y]))?;
        }
    }
    attr::set(c, &this, "_shape_eqn", Value::None)?;
    let shape = attr::get(c, &this, "get_shape_eqn")?;
    attr::set(c, &this, "_shape_eqn", shape)?;
    Ok(Value::None)
}
fn crown(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "_crown_x", a.value(1))?;
    attr::set(c, &this, "_crown_y", a.value(2))?;
    attr::set(c, &this, "_shape_eqn", Value::None)?;
    let shape = attr::get(c, &this, "get_shape_eqn")?;
    attr::set(c, &this, "_shape_eqn", shape)?;
    Ok(Value::None)
}
pub static SUPPORTS: Op = Op::method(
    "Arch.change_support_position",
    "sympy.physics.continuum_mechanics.arch.Arch.change_support_position",
    "Arch",
    &[
        pos("self", Ty::Any),
        opt("left_support", Ty::Any, Lit::None),
        opt("right_support", Ty::Any, Lit::None),
    ],
    Ty::Any,
    supports,
)
.borrow_objects();
pub static CROWN: Op = Op::method(
    "Arch.change_crown_position",
    "sympy.physics.continuum_mechanics.arch.Arch.change_crown_position",
    "Arch",
    &[
        pos("self", Ty::Any),
        opt("crown_x", Ty::Any, Lit::None),
        opt("crown_y", Ty::Any, Lit::None),
    ],
    Ty::Any,
    crown,
)
.borrow_objects();
crate::register_ops! {SUPPORTS,CROWN}
