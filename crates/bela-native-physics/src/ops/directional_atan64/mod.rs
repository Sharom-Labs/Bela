//! Source directional angles; scalar defaults compose existing expression math.
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::{Error, Func};
const HOME: &str = "sympy.physics.mechanics.wrapping_geometry";
fn number(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    c.truthy(&attr::get(c, value, "is_number")?)
}
fn arg(c: &Ctx<'_>, value: &Value, index: i64) -> Result<Value> {
    slot::get_item(c, &attr::get(c, value, "args")?, &Value::int(index))
}
fn tan(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let class = base::global_value(c, HOME, "tan", Value::Class("tan".into()))?;
    c.host.instance_of(value, &class)
}
fn circle(c: &Ctx<'_>) -> Result<Value> {
    let pi = base::global_value(
        c,
        HOME,
        "pi",
        Value::Expr(c.core.special(bela_core::Special::Pi)),
    )?;
    raw_ops::binary(c, Arith::Mul, &Value::int(2), &pi)
}
fn directional(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let numerator = a.value(0);
    let denominator = a.value(1);
    if number(c, &numerator)? && number(c, &denominator)? {
        let atan = base::global_value(c, HOME, "atan2", Value::Builtin("_direction_atan64"))?;
        let mut angle = if matches!(atan, Value::Builtin("_direction_atan64")) {
            Value::Expr(c.core.func(
                Func::Atan2,
                &[c.sympify_expr(&numerator)?, c.sympify_expr(&denominator)?],
            )?)
        } else {
            base::construct(c, &atan, vec![numerator, denominator], vec![])?
        };
        if c.truthy(&c.host.rich_compare("<", &angle, &Value::int(0))?)? {
            let turn = circle(c)?;
            angle = match c.host.inplace_operator("+", &angle, &turn)? {
                Some(value) => value,
                None => raw_ops::binary(c, Arith::Add, &angle, &turn)?,
            };
        }
        return Ok(angle);
    }
    if number(c, &numerator)? {
        let numerator = c.host.format_object(&numerator)?;
        let denominator = c.host.format_object(&denominator)?;
        return Err(Error::NotImplemented(format!("Cannot compute a directional atan when the numerator {numerator} is numeric and the denominator {denominator} is symbolic.")).into());
    }
    if number(c, &denominator)? {
        let numerator = c.host.format_object(&numerator)?;
        let denominator = c.host.format_object(&denominator)?;
        return Err(Error::NotImplemented(format!("Cannot compute a directional atan when the numerator {numerator} is symbolic and the denominator {denominator} is numeric.")).into());
    }
    let sympify = base::global_value(c, HOME, "sympify", Value::Builtin("_direction_sympify64"))?;
    let simplify = base::global_value(c, HOME, "trigsimp", Value::Builtin("_direction_trig64"))?;
    let ratio = c.host.div(c.core, &numerator, &denominator)?;
    let ratio = if matches!(simplify, Value::Builtin("_direction_trig64")) {
        let op = &super::simplify::TRIGSIMP;
        op.run(
            c,
            &crate::bind(op, vec![ratio], Vec::<(String, Value)>::new())?,
        )?
    } else {
        base::construct(c, &simplify, vec![ratio], vec![])?
    };
    let ratio = if matches!(sympify, Value::Builtin("_direction_sympify64")) {
        Value::Expr(c.sympify_expr(&ratio)?)
    } else {
        base::construct(c, &sympify, vec![ratio], vec![])?
    };
    if tan(c, &ratio)? {
        return arg(c, &ratio, 0);
    }
    if c.truthy(&attr::get(c, &ratio, "is_Mul")?)? {
        let first = arg(c, &ratio, 0)?;
        let integer = base::global_value(c, HOME, "Integer", Value::Builtin("_direction_int64"))?;
        let minus_one = if matches!(integer, Value::Builtin("_direction_int64")) {
            Value::Expr(c.core.integer(-1))
        } else {
            base::construct(c, &integer, vec![Value::int(-1)], vec![])?
        };
        if c.truthy(&c.host.rich_compare("==", &first, &minus_one)?)?
            && tan(c, &arg(c, &ratio, 1)?)?
        {
            let turn = circle(c)?;
            let angle = arg(c, &arg(c, &ratio, 1)?, 0)?;
            return raw_ops::binary(c, Arith::Sub, &turn, &angle);
        }
    }
    let ratio = c.host.format_object(&ratio)?;
    Err(Error::NotImplemented(format!(
        "Cannot compute a directional atan for the value {ratio}."
    ))
    .into())
}
pub static DIRECTIONAL: Op = Op::function(
    "_directional_atan",
    "sympy.physics.mechanics.wrapping_geometry._directional_atan",
    &[pos("numerator", Ty::Any), pos("denominator", Ty::Any)],
    Ty::Any,
    directional,
)
.borrow_objects();
crate::register_ops! {DIRECTIONAL}
