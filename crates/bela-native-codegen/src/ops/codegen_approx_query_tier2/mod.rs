//! Approximation predicates preserve source attribute access and short circuits.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static SERIESAPPROX_QUERY: Op = Op::method(
    "SeriesApprox.query",
    "sympy.codegen.approximations.SeriesApprox.query",
    "SeriesApprox",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    seriesapprox_query,
)
.borrow_objects();
pub static SUMAPPROX_QUERY: Op = Op::method(
    "SumApprox.query",
    "sympy.codegen.approximations.SumApprox.query",
    "SumApprox",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    sumapprox_query,
)
.borrow_objects();

fn sumapprox_query(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(1);
    // A portable FunctionRef is a function class, not an application. Its
    // inherited Basic class flag is False (runtime classes use their attribute).
    if matches!(expr, Value::Function(_)) {
        return Ok(Value::Bool(false));
    }
    attr::get(c, &expr, "is_Add")
}

fn seriesapprox_query(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(1);
    let function = if matches!(expr, Value::Function(_)) {
        Value::Bool(true)
    } else {
        attr::get(c, &expr, "is_Function")?
    };
    if !c.host.truthy(&function)? {
        return Ok(function);
    }
    let undefined = base::global_value(
        c,
        "sympy.codegen.approximations",
        "UndefinedFunction",
        Value::Class("UndefinedFunction".into()),
    )?;
    if c.host.instance_of(&expr, &undefined)? {
        return Ok(Value::Bool(false));
    }
    let args = attr::get(c, &expr, "args")?;
    Ok(Value::Bool(c.host.len_object(&args)? == 1))
}

crate::register_ops! { SERIESAPPROX_QUERY, SUMAPPROX_QUERY, }
