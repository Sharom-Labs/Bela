//! Arch member placement using existing scalar operations and live globals.
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
const HOME: &str = "sympy.physics.continuum_mechanics.arch";
/// Source min(left[1], right[1]), including live module overrides.
fn minimum(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let function = base::global_value(c, HOME, "min", Value::Builtin("_arch_min41"))?;
    let left = slot::get_item(c, &attr::get(c, this, "_left_support")?, &Value::int(1))?;
    let right = slot::get_item(c, &attr::get(c, this, "_right_support")?, &Value::int(1))?;
    if !matches!(function, Value::Builtin("_arch_min41")) {
        return base::construct(c, &function, vec![left, right], vec![]);
    }
    if c.host.compare("<", &right, &left)? {
        Ok(right)
    } else {
        Ok(left)
    }
}
/// Runtime division; import native expression results from nested protocols.
fn divide(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    let local = |v: &Value| -> Result<Value> {
        Ok(match v {
            Value::Expr(e) => Value::Expr(c.core.import(e)?),
            other => other.clone(),
        })
    };
    c.host.div(c.core, &local(a)?, &local(b)?)
}
fn member(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let y = a.value(1);
    let high = c.host.compare(">", &y, &attr::get(c, &this, "_crown_y")?)?;
    let invalid = if high {
        true
    } else {
        c.host.compare("<", &y, &minimum(c, &this)?)?
    };
    if invalid {
        let low = minimum(c, &this)?;
        let low = c.host.format_object(&low)?;
        let high = attr::get(c, &this, "_crown_y")?;
        let high = c.host.format_object(&high)?;
        return Err(bela_core::Error::InvalidArgument(format!(
            "position of support must be between y={low} and y={high}"
        ))
        .into());
    }
    let symbol = base::global_value(c, HOME, "Symbol", Value::Builtin("_arch_symbol41"))?;
    let x = if matches!(symbol, Value::Builtin("_arch_symbol41")) {
        Value::Expr(c.core.symbol("x"))
    } else {
        base::construct(c, &symbol, vec![Value::str("x")], vec![])?
    };
    let function = base::global_value(c, HOME, "diff", Value::Builtin("_arch_diff41"))?;
    let shape = attr::get(c, &this, "_shape_eqn")?;
    let derivative = if matches!(function, Value::Builtin("_arch_diff41")) {
        let op = &crate::ops::calculus::DIFF;
        let shape = match shape {
            Value::Expr(e) => Value::Expr(c.core.import(&e)?),
            other => other,
        };
        op.run(
            c,
            &crate::bind(op, vec![shape, x.clone()], Vec::<(String, Value)>::new())?,
        )?
    } else {
        base::construct(c, &function, vec![shape, x.clone()], vec![])?
    };
    let subs = attr::get(c, &derivative, "subs")?;
    let crown = attr::get(c, &this, "_crown_x")?;
    let shifted = raw_ops::binary(c, Arith::Add, &crown, &Value::int(1))?;
    let slope = base::construct(c, &subs, vec![x, shifted], vec![])?;
    let curvature = divide(c, &slope, &Value::int(2))?;
    let function = base::global_value(c, HOME, "sqrt", Value::Builtin("_arch_sqrt41"))?;
    let crown = attr::get(c, &this, "_crown_y")?;
    let height = raw_ops::binary(c, Arith::Sub, &y, &crown)?;
    let ratio = divide(c, &height, &curvature)?;
    let offset = if matches!(function, Value::Builtin("_arch_sqrt41")) {
        let op = &crate::ops::elementary::SQRT;
        op.run(
            c,
            &crate::bind(op, vec![ratio], Vec::<(String, Value)>::new())?,
        )?
    } else {
        base::construct(c, &function, vec![ratio], vec![])?
    };
    let x1 = raw_ops::binary(c, Arith::Add, &attr::get(c, &this, "_crown_x")?, &offset)?;
    let x2 = raw_ops::binary(c, Arith::Sub, &attr::get(c, &this, "_crown_x")?, &offset)?;
    attr::set(c, &this, "_member", Value::Tuple(vec![x1, x2, y]))?;
    Ok(Value::None)
}
pub static MEMBER: Op = Op::method(
    "Arch.add_member",
    "sympy.physics.continuum_mechanics.arch.Arch.add_member",
    "Arch",
    &[pos("self", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    member,
)
.borrow_objects();
crate::register_ops! {MEMBER}
