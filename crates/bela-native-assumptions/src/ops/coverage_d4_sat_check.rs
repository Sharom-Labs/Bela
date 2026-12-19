//! SAT classification from two independently extended copies of the fact base.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

pub static CHECK_SATISFIABILITY: Op = Op::function(
    "check_satisfiability",
    "sympy.assumptions.satask.check_satisfiability",
    &[
        pos("prop", Ty::Any),
        pos("_prop", Ty::Any),
        pos("factbase", Ty::Any),
    ],
    Ty::Any,
    check_satisfiability,
)
.borrow_objects();

crate::register_ops! { CHECK_SATISFIABILITY, }

fn satisfiable(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if c.host.exports_containers() {
        let solver = c.host.module_namespace_value(
            "sympy.assumptions.satask",
            "satisfiable",
            Value::Builtin("satisfiable"),
        )?;
        return c.host.call_kw_preserving(&solver, vec![value], vec![]);
    }
    let op = &bela_native_logic::ops::logic_sat::SATISFIABLE;
    op.run(
        c,
        &crate::bind(op, vec![value], Vec::<(String, Value)>::new())?,
    )
}

fn check_satisfiability(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let factbase = a.value(2);
    let sat_true = attr::call(c, &factbase, "copy", vec![])?;
    let sat_false = attr::call(c, &factbase, "copy", vec![])?;
    attr::call(c, &sat_true, "add_from_cnf", vec![a.value(0)])?;
    attr::call(c, &sat_false, "add_from_cnf", vec![a.value(1)])?;
    let can_be_true = satisfiable(c, sat_true)?;
    let can_be_false = satisfiable(c, sat_false)?;
    // Re-test the returned objects in source order: live solver replacements
    // can return objects whose __bool__ changes or raises on a later call.
    if c.truthy(&can_be_true)? && c.truthy(&can_be_false)? {
        return Ok(Value::None);
    }
    if c.truthy(&can_be_true)? && !c.truthy(&can_be_false)? {
        return Ok(Value::Bool(true));
    }
    if !c.truthy(&can_be_true)? && c.truthy(&can_be_false)? {
        return Ok(Value::Bool(false));
    }
    if !c.truthy(&can_be_true)? && !c.truthy(&can_be_false)? {
        return Err(Error::InvalidArgument("Inconsistent assumptions".into()).into());
    }
    Ok(Value::None)
}
