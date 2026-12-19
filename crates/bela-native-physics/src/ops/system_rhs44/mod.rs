//! System RHS delegation and SymbolicSystem explicit-form matrix composition.
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
fn rhs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let method = attr::get(c, &a.value(0), "eom_method")?;
    let function = attr::get(c, &method, "rhs")?;
    base::construct(
        c,
        &function,
        vec![],
        vec![("inv_method".into(), a.value(1))],
    )
}
/// Source identity check, also for an unchanged borrowed runtime None.
fn is_none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}
fn explicit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if !is_none(c, &attr::get(c, &this, "_comb_explicit_rhs")?) {
        return Err(
            bela_core::Error::Attribute("comb_explicit_rhs is already formed.".into()).into(),
        );
    }
    let kinematic = if c.host.exports_containers() {
        c.host.optional_attribute(&this, "kin_explicit_rhs")?
    } else {
        match attr::get(c, &this, "kin_explicit_rhs") {
            Ok(value) => Some(value),
            Err(crate::NativeError::Core(bela_core::Error::Attribute(_))) => None,
            Err(error) => return Err(error),
        }
    };
    let out = if let Some(kinematic) = kinematic.filter(|v| !is_none(c, v)) {
        let matrix = attr::get(c, &this, "_dyn_implicit_mat")?;
        let solve = attr::get(c, &matrix, "LUsolve")?;
        let force = attr::get(c, &this, "_dyn_implicit_rhs")?;
        let dynamic = base::construct(c, &solve, vec![force], vec![])?;
        attr::call(c, &kinematic, "col_join", vec![dynamic])?
    } else {
        let matrix = attr::get(c, &this, "_comb_implicit_mat")?;
        let solve = attr::get(c, &matrix, "LUsolve")?;
        let force = attr::get(c, &this, "_comb_implicit_rhs")?;
        base::construct(c, &solve, vec![force], vec![])?
    };
    attr::set(c, &this, "_comb_explicit_rhs", out)?;
    Ok(Value::None)
}
pub static RHS: Op = Op::method(
    "System.rhs",
    "sympy.physics.mechanics.system.System.rhs",
    "System",
    &[pos("self", Ty::Any), opt("inv_method", Ty::Any, Lit::None)],
    Ty::Any,
    rhs,
)
.borrow_objects();
pub static EXPLICIT: Op = Op::method(
    "SymbolicSystem.compute_explicit_form",
    "sympy.physics.mechanics.system.SymbolicSystem.compute_explicit_form",
    "SymbolicSystem",
    &[pos("self", Ty::Any)],
    Ty::Any,
    explicit,
)
.borrow_objects();
crate::register_ops! {RHS,EXPLICIT}
