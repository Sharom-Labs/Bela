//! Degree reduction over the live annihilator, with source-lazy coefficient calls.
use crate::object::{attr, base, generator, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

pub static HOLONOMICFUNCTION_DEGREE: Op = Op::method(
    "HolonomicFunction.degree",
    "sympy.holonomic.holonomic.HolonomicFunction.degree",
    "HolonomicFunction",
    &[pos("self", Ty::Any)],
    Ty::Any,
    degree,
)
.borrow_objects();

crate::register_ops! { HOLONOMICFUNCTION_DEGREE, }

fn degree(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let maximum = base::global_value(c, "sympy.holonomic.holonomic", "max", Value::Builtin("max"))?;
    let annihilator = attr::get(c, &a.value(0), "annihilator")?;
    let coefficients = attr::get(c, &annihilator, "listofpoly")?;
    let iterator = iter::of(c, &coefficients)?;
    let degrees = generator::generator(vec![iterator], |c, frame| {
        let Some(coefficient) = c.host.next_slot_object(&frame[0])? else {
            return Ok(None);
        };
        match attr::call(c, &coefficient, "degree", vec![]) {
            Ok(value) => Ok(Some(value)),
            Err(error) => {
                if c.host.is_stop_iteration(&error) {
                    Err(c
                        .host
                        .runtime_error_with_cause("generator raised StopIteration", error)?)
                } else {
                    Err(error)
                }
            }
        }
    });
    if !matches!(maximum, Value::Builtin("max")) {
        return base::construct(c, &maximum, vec![degrees], vec![]);
    }
    let Some(mut maximum) = c.host.next_slot_object(&degrees)? else {
        let message = if c.host.cpython_minor() == 11 {
            "max() arg is an empty sequence"
        } else {
            "max() iterable argument is empty"
        };
        return Err(Error::InvalidArgument(message.into()).into());
    };
    while let Some(value) = c.host.next_slot_object(&degrees)? {
        if c.host.compare(">", &value, &maximum)? {
            maximum = value;
        }
    }
    Ok(maximum)
}
