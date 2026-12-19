//! Cable solves over the existing continuum mathematics and owned state.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Expr};
use bela_physics::continuum::cable::CablePointLoad;
use bela_physics::continuum::cable::CableSupport;
const HOME: &str = "sympy.physics.continuum_mechanics.cable";
/// Scalar indexing of the existing support/load containers.
fn scalar(c: &Ctx<'_>, value: &Value, index: i64) -> Result<Expr> {
    c.sympify_expr(&slot::get_item(c, value, &Value::int(index))?)
}
/// Preserve the label and its first item for source tension symbol naming.
fn support(c: &Ctx<'_>, label: Value, position: Value) -> Result<CableSupport> {
    Ok(CableSupport {
        x: scalar(c, &position, 0)?,
        y: scalar(c, &position, 1)?,
        label: c.host.format_object(&label)?,
        initial: c
            .host
            .format_object(&slot::get_item(c, &label, &Value::int(0))?)?,
    })
}
/// Read the current two support labels and coordinate pairs.
fn supports(c: &Ctx<'_>, this: &Value) -> Result<(CableSupport, CableSupport)> {
    let labels = attr::get(c, this, "_support_labels")?;
    let left = support(
        c,
        slot::get_item(c, &labels, &Value::int(0))?,
        attr::get(c, this, "_left_support")?,
    )?;
    let right = support(
        c,
        slot::get_item(c, &labels, &Value::int(1))?,
        attr::get(c, this, "_right_support")?,
    )?;
    Ok((left, right))
}
/// Update a retained reaction mapping rather than replacing its owner.
fn reactions(c: &Ctx<'_>, this: &Value, entries: Vec<(Expr, Expr)>) -> Result<()> {
    let mapping = attr::get(c, this, "_reaction_loads")?;
    for (key, value) in entries {
        slot::set_item(c, &mapping, Value::Expr(key), Value::Expr(value))?;
    }
    Ok(())
}
/// Point loads retain source insertion order until the existing load sorter.
fn point_loads(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let positions = attr::get(c, this, "_loads_position")?;
    let point = slot::get_item(c, &attr::get(c, this, "_loads")?, &Value::str("point_load"))?;
    let items = attr::call(c, &positions, "items", vec![])?;
    let iterator = iter::of(c, &items)?;
    let mut loads = vec![];
    while let Some(item) = c.host.next_item(&iterator)? {
        let label = slot::get_item(c, &item, &Value::int(0))?;
        let position = slot::get_item(c, &item, &Value::int(1))?;
        let load = slot::get_item(c, &point, &label)?;
        loads.push(CablePointLoad {
            label: c.host.format_object(&label)?,
            x: scalar(c, &position, 0)?,
            y: scalar(c, &position, 1)?,
            magnitude: scalar(c, &load, 0)?,
            direction: scalar(c, &load, 1)?,
        });
    }
    let order = c.core.cable_load_order(&loads)?;
    let loads: Vec<_> = order.into_iter().map(|i| loads[i].clone()).collect();
    let (left, right) = supports(c, this)?;
    let tension = attr::get(c, this, "_tension")?;
    attr::call(c, &tension, "clear", vec![])?;
    let solution = c.core.cable_solve_point_loads(&left, &right, &loads)?;
    for (key, value) in solution.tensions {
        slot::set_item(c, &tension, Value::Expr(key), Value::Expr(value))?;
    }
    attr::set(c, this, "_length", Value::Expr(solution.length))?;
    attr::set(c, this, "_tension_func", Value::Expr(solution.tension_func))?;
    reactions(c, this, solution.reactions)?;
    Ok(Value::None)
}
/// Distributed-load solves store the lowest point before any later failure.
fn distributed(c: &Ctx<'_>, this: &Value, args: &[Value]) -> Result<Value> {
    let Some(lowest) = args.first() else {
        return Err(Error::InvalidArgument("Provide the lowest point of the cable".into()).into());
    };
    let sympify = base::global_value(c, HOME, "sympify", Value::Builtin("_cable_sympify60"))?;
    let lowest = if matches!(sympify, Value::Builtin("_cable_sympify60")) {
        Value::Expr(c.sympify_expr(lowest)?)
    } else {
        base::construct(c, &sympify, vec![lowest.clone()], vec![])?
    };
    attr::set(c, this, "_lowest_x_global", lowest.clone())?;
    let lowest = c.sympify_expr(&lowest)?;
    let (left, right) = supports(c, this)?;
    let loads = slot::get_item(
        c,
        &attr::get(c, this, "_loads")?,
        &Value::str("distributed"),
    )?;
    let values = attr::call(c, &loads, "values", vec![])?;
    let iterator = iter::of(c, &values)?;
    let mut values = vec![];
    while let Some(value) = c.host.next_item(&iterator)? {
        values.push(value);
    }
    let applied = c.sympify_expr(&slot::get_item(c, &Value::List(values), &Value::int(0))?)?;
    let solution = c
        .core
        .cable_solve_distributed(&left, &right, &lowest, &applied)?;
    attr::set(c, this, "_lowest_y_global", Value::Expr(solution.lowest_y))?;
    let tension = attr::get(c, this, "_tension")?;
    attr::call(c, &tension, "clear", vec![])?;
    slot::set_item(
        c,
        &tension,
        Value::str("distributed"),
        Value::Expr(solution.tension),
    )?;
    reactions(c, this, solution.reactions?)?;
    Ok(Value::None)
}
fn solve(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if slot::len(c, &attr::get(c, &this, "_loads_position")?)? != 0 {
        point_loads(c, &this)
    } else {
        let loads = slot::get_item(
            c,
            &attr::get(c, &this, "_loads")?,
            &Value::str("distributed"),
        )?;
        if slot::len(c, &loads)? != 0 {
            distributed(c, &this, &a.varargs)
        } else {
            Ok(Value::None)
        }
    }
}
pub static SOLVE: Op = Op::method(
    "Cable.solve",
    "sympy.physics.continuum_mechanics.cable.Cable.solve",
    "Cable",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    solve,
)
.borrow_objects();
crate::register_ops! {SOLVE}
