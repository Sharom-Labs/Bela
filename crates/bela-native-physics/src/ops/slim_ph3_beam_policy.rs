//! Beam string/join policy shared by hosted views and native A7 instances.
use crate::object::{attr, base};
use crate::op::{Lit, opt, pos};
use crate::{Ctx, Op, Result, Ty, Value};
use super::slim_ph1_protocol as protocol;
const MODULE: &str = "sympy.physics.continuum_mechanics.beam";

fn stringify(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let section = attr::get(c, this, "_cross_section")?;
    let shape = if c.truthy(&section)? { section } else { attr::get(c, this, "_second_moment")? };
    let format = |value| base::call_global(c, "sympy", "sstr", vec![value], vec![], |c, args| {
        Ok(Value::str(&c.host.to_str(&args[0])?))
    }).and_then(|value| protocol::text(c, &value));
    Ok(Value::str(&format!("Beam({}, {}, {})",
        format(attr::get(c, this, "_length")?)?,
        format(attr::get(c, this, "_elastic_modulus")?)?, format(shape)?)))
}
fn le(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if c.host.exports_containers() { c.host.rich_compare("<=", a, b) }
    else { protocol::call(c, "sympy", "Le", vec![a.clone(), b.clone()]) }
}
fn join(c: &Ctx<'_>, this: &Value, other: &Value, via: &str) -> Result<Value> {
    let x = attr::get(c, this, "variable")?;
    let elastic = attr::get(c, this, "elastic_modulus")?;
    let length = protocol::py_binary(c, crate::Arith::Add,
        &attr::get(c, this, "length")?, &attr::get(c, other, "length")?)?;
    if c.truthy(&c.host.rich_compare("!=", &elastic, &attr::get(c, other, "elastic_modulus")?)?)? {
        return Err(bela_core::Error::NotImplemented(
            "Joining beams with different Elastic modulus is not implemented.".into()).into());
    }
    let moment = attr::get(c, this, "second_moment")?;
    let combined = if c.truthy(&c.host.rich_compare("!=", &moment, &attr::get(c, other, "second_moment")?)?)? {
        // Read each field at its source occurrence: comparisons can reenter.
        let first = Value::Tuple(vec![moment, le(c, &x, &attr::get(c, this, "length")?)?]);
        let second = Value::Tuple(vec![attr::get(c, other, "second_moment")?, le(c, &x, &length)?]);
        protocol::call(c, "sympy", "Piecewise", vec![first, second])?
    } else { moment };
    let class = base::global_value(c, MODULE, "Beam", Value::ClassIdentity(super::slim_ph3_beam_state::CLASS.identity()))?;
    if via != "fixed" && via != "hinge" { return Ok(Value::None); }
    // Preserve the fourth positional argument quirk (variable passed as area).
    let beam = base::construct(c, &class, vec![length, elastic, combined, x], vec![])?;
    attr::set(c, &beam, "_joined_beam", Value::Bool(true))?;
    if via == "hinge" { attr::call(c, &beam, "apply_rotation_hinge", vec![attr::get(c, this, "length")?])?; }
    Ok(beam)
}
static STRING: Op = Op::function(
    "_slim_ph3_beam_str", "sympy_bela._runtime._slim_ph3_beam_str",
    &[pos("self", Ty::Any)], Ty::Any, |c, a| stringify(c, &a.value(0)),
).borrow_objects();
static JOIN: Op = Op::function(
    "_slim_ph3_beam_join", "sympy_bela._runtime._slim_ph3_beam_join",
    &[pos("self", Ty::Any), pos("beam", Ty::Any), pos("via", Ty::Str)], Ty::Any,
    |c, a| join(c, &a.value(0), &a.value(1), &c.string(&a.value(2), "via")?),
).borrow_objects();
pub static STRING_METHOD: Op = Op::method(
    "Beam.__str__", "sympy.physics.continuum_mechanics.beam.Beam.__str__", "Beam",
    &[pos("self", Ty::Any)], Ty::Any, |c, a| stringify(c, &a.value(0)),
).borrow_objects();
pub static JOIN_METHOD: Op = Op::method(
    "Beam.join", "sympy.physics.continuum_mechanics.beam.Beam.join", "Beam",
    &[pos("self", Ty::Any), pos("beam", Ty::Any), opt("via", Ty::Str, Lit::Str("fixed"))],
    Ty::Any, |c, a| join(c, &a.value(0), &a.value(1), &c.string(&a.value(2), "via")?),
).borrow_objects();
crate::register_ops! { STRING, JOIN }
