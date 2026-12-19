//! Canonical quantum bracket evaluation on real symbolic operands.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_physics::quantum as q;
use bela_physics::quantum::QRole;
const HOME: &str = "sympy.physics.quantum.anticommutator";
fn two(c: &Ctx<'_>, value: Value) -> Result<[Value; 2]> {
    let iterator = iter::of(c, &value)?;
    let mut values = Vec::new();
    for _ in 0..2 {
        values.push(c.host.next_object(&iterator)?.ok_or_else(|| {
            bela_core::Error::InvalidArgument(format!(
                "not enough values to unpack (expected 2, got {})",
                values.len()
            ))
        })?);
    }
    if c.host.next_object(&iterator)?.is_some() {
        return Err(bela_core::Error::InvalidArgument(
            "too many values to unpack (expected 2)".into(),
        )
        .into());
    }
    Ok([values.remove(0), values.remove(0)])
}
fn cnc(c: &Ctx<'_>, value: &Value) -> Result<[Value; 2]> {
    if !c.host.exports_containers()
        && let Some(expr) = c.host.basic_expr(value)?
    {
        let (commuting, other) = c.core.args_cnc_split(&expr);
        return Ok([
            Value::List(commuting.into_iter().map(Value::Expr).collect()),
            Value::List(other.into_iter().map(Value::Expr).collect()),
        ]);
    }
    two(c, attr::call(c, value, "args_cnc", vec![])?)
}
fn mul(c: &Ctx<'_>, function: &Value, values: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers()
        && matches!(function, Value::Class(name) if name.as_ref() == "Mul")
    {
        return Ok(Value::Expr(
            c.core.mul(
                values
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            )?,
        ));
    }
    base::construct(c, function, values, vec![])
}
fn from_args(c: &Ctx<'_>, home: &'static str, value: Value) -> Result<Value> {
    let class = base::global_value(c, home, "Mul", Value::Class("Mul".into()))?;
    if !c.host.exports_containers()
        && matches!(&class, Value::Class(name) if name.as_ref() == "Mul")
    {
        let values = iter::items(c, &value)?
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(q::ops::mul_from_args(c.core, values)));
    }
    attr::call(c, &class, "_from_args", vec![value])
}
fn construct(c: &Ctx<'_>, class: &Value, left: Value, right: Value) -> Result<Value> {
    if !c.host.exports_containers() {
        let quantum = if let Value::Class(name) = class {
            QRole::from_name(name.rsplit('.').next().unwrap_or(name)).and_then(q::registry::builtin)
        } else {
            c.host.quantum_class(class)?
        };
        if let Some(class) = quantum {
            return Ok(Value::Expr(c.core.q_new(
                &class,
                vec![c.sympify_expr(&left)?, c.sympify_expr(&right)?],
            )?));
        }
    }
    base::construct(c, class, vec![left, right], vec![])
}
fn integer_two(c: &Ctx<'_>, home: &'static str) -> Result<Value> {
    let integer = base::global_value(c, home, "Integer", Value::Class("Integer".into()))?;
    if !c.host.exports_containers()
        && matches!(&integer, Value::Class(name) if name.as_ref() == "Integer")
    {
        return Ok(Value::Expr(c.core.integer(2)));
    }
    base::construct(c, &integer, vec![Value::int(2)], vec![])
}
fn square(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Some(raw) = crate::raw_ops::operand(c, value, "__pow__")? {
        return Ok(match raw {
            Value::Int(n) => {
                let n = n.to_big();
                Value::Int((&n * &n).into())
            }
            Value::Bool(value) => Value::int(i64::from(value)),
            Value::Float(value) => Value::Float(value.powf(2.0)),
            Value::Expr(expr) => Value::Expr(c.core.pow(&expr, &c.core.integer(2))?),
            _ => {
                return Err(bela_core::Error::Type(format!(
                    "unsupported operand type(s) for ** or pow(): '{}' and 'int'",
                    c.host.type_name(value)
                ))
                .into());
            }
        });
    }
    c.host
        .binary_object("**", value, &Value::int(2))?
        .ok_or_else(|| {
            bela_core::Error::Type(format!(
                "unsupported operand type(s) for ** or pow(): '{}' and 'int'",
                c.host.type_name(value)
            ))
            .into()
        })
}
fn commuting(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if !c.host.exports_containers()
        && let Some(expr) = c.host.basic_expr(value)?
    {
        return Ok(bela_core::assume::commutes(&expr));
    }
    c.truthy(&attr::get(c, value, "is_commutative")?)
}
fn singleton(c: &Ctx<'_>, home: &'static str, name: &str) -> Result<Value> {
    let s = base::global_value(c, home, "S", Value::Builtin("_anti_S103"))?;
    if matches!(s, Value::Builtin("_anti_S103")) {
        Ok(Value::Expr(c.core.integer(if name == "Zero" {
            0
        } else {
            -1
        })))
    } else {
        attr::get(c, &s, name)
    }
}
pub fn evaluate_bracket(c: &Ctx<'_>, a: &Args, home: &'static str, anti: bool) -> Result<Value> {
    let class = a.value(0);
    let left = a.value(1);
    let right = a.value(2);
    if !c.truthy(&left)? || !c.truthy(&right)? {
        return singleton(c, home, "Zero");
    }
    if c.truthy(&c.host.rich_compare("==", &left, &right)?)? {
        if !anti {
            return singleton(c, home, "Zero");
        }
        let two = integer_two(c, home)?;
        let squared = square(c, &left)?;
        return c.host.mul(c.core, &two, &squared);
    }
    if commuting(c, &left)? || commuting(c, &right)? {
        if !anti {
            return singleton(c, home, "Zero");
        }
        let product = c.host.mul(c.core, &integer_two(c, home)?, &left)?;
        return c.host.mul(c.core, &product, &right);
    }
    let [ca, nca] = cnc(c, &left)?;
    let [cb, ncb] = cnc(c, &right)?;
    let commuting = match (&ca, &cb) {
        (Value::List(a), Value::List(b)) => Value::List(a.iter().chain(b).cloned().collect()),
        _ => crate::raw_ops::binary(c, crate::Arith::Add, &ca, &cb)?,
    };
    if c.truthy(&commuting)? {
        let outer = base::global_value(c, home, "Mul", Value::Class("Mul".into()))?;
        let inner = base::global_value(c, home, "Mul", Value::Class("Mul".into()))?;
        let coefficient = mul(c, &inner, iter::items(c, &commuting)?)?;
        let nc_left = from_args(c, home, nca)?;
        let nc_right = from_args(c, home, ncb)?;
        let bracket = construct(c, &class, nc_left, nc_right)?;
        return mul(c, &outer, vec![coefficient, bracket]);
    }
    let compare = if !c.host.exports_containers()
        && let (Some(left), Some(right)) = (c.host.basic_expr(&left)?, c.host.basic_expr(&right)?)
    {
        Value::int(match bela_core::order::compare(&left, &right) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        })
    } else {
        attr::call(c, &left, "compare", vec![right.clone()])?
    };
    if c.truthy(&c.host.rich_compare("==", &compare, &Value::int(1))?)? {
        if anti {
            return construct(c, &class, right, left);
        }
        let sign = singleton(c, home, "NegativeOne")?;
        let reordered = construct(c, &class, right, left)?;
        return c.host.mul(c.core, &sign, &reordered);
    }
    Ok(Value::None)
}
fn eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    evaluate_bracket(c, a, HOME, true)
}
pub static ANTICOMMUTATOR_EVAL: Op = Op::method(
    "AntiCommutator.eval",
    "sympy.physics.quantum.anticommutator.AntiCommutator.eval",
    "AntiCommutator",
    &[pos("cls", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    eval,
)
.classmethod()
.borrow_objects();
crate::register_ops! { ANTICOMMUTATOR_EVAL }
