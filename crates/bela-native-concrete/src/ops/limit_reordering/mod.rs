//! Reordering discrete limits with source index lookup and dependency checks.

use crate::object::{attr, iter, set, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, NativeError, Result, Value};
use bela_core::{Compound, Error, Node};

pub static EXPRWITHINTLIMITS_REORDER: Op = Op::method(
    "ExprWithIntLimits.reorder",
    "sympy.concrete.expr_with_intlimits.ExprWithIntLimits.reorder",
    "ExprWithIntLimits",
    &[pos("expr", Ty::Any), varargs("arg", Ty::Any)],
    Ty::Any,
    reorder,
)
.borrow_objects();

pub static EXPRWITHINTLIMITS_REORDER_LIMIT: Op = Op::method(
    "ExprWithIntLimits.reorder_limit",
    "sympy.concrete.expr_with_intlimits.ExprWithIntLimits.reorder_limit",
    "ExprWithIntLimits",
    &[pos("expr", Ty::Any), pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    reorder_limit,
)
.borrow_objects();

pub fn index(c: &Ctx<'_>, value: &Value, index: Value) -> Result<Value> {
    if !c.host.exports_containers() && matches!(value, Value::Expr(_)) {
        return c.host.call_operation(
            c,
            &super::limit_reversal::EXPRWITHINTLIMITS_INDEX,
            vec![value.clone(), index],
        );
    }
    attr::call(c, value, "index", vec![index])
}

pub fn builtin_int(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        return Ok(matches!(value, Value::Int(_) | Value::Bool(_)));
    }
    c.host
        .instance_of(value, &Value::Class("builtins.int".into()))
}

pub fn reorder(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let original = a.value(0);
    let mut result = original.clone();
    for pair in &a.varargs {
        if slot::len(c, pair)? != 2 {
            return Err(NativeError::raised(
                c,
                "builtins",
                "ValueError",
                vec![pair.clone(), Value::str("Invalid number of arguments")],
            ));
        }
        let mut x = slot::get_item(c, pair, &Value::int(0))?;
        let mut y = slot::get_item(c, pair, &Value::int(1))?;
        if !builtin_int(c, &slot::get_item(c, pair, &Value::int(0))?)? {
            x = index(c, &original, slot::get_item(c, pair, &Value::int(0))?)?;
        }
        if !builtin_int(c, &slot::get_item(c, pair, &Value::int(1))?)? {
            y = index(c, &original, slot::get_item(c, pair, &Value::int(1))?)?;
        }
        result = if !c.host.exports_containers() && matches!(result, Value::Expr(_)) {
            c.host
                .call_operation(c, &EXPRWITHINTLIMITS_REORDER_LIMIT, vec![result, x, y])?
        } else {
            attr::call(c, &result, "reorder_limit", vec![x, y])?
        };
    }
    Ok(result)
}

pub fn free_symbols(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(expr) = value
    {
        return Ok(Value::Set(
            c.core
                .free_symbols(expr)
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ));
    }
    attr::get(c, value, "free_symbols")
}

pub fn reorder_limit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let limits = super::limit_reversal::field(c, &value, "limits")?;
    let variables = iter::items(c, &limits)?
        .iter()
        .map(|limit| slot::get_item(c, limit, &Value::int(0)))
        .collect::<Result<Vec<_>>>()?;
    let variables = Value::Shared(set::from_items(c, set::Flavor::Set, variables)?.object());
    let x = a.value(1);
    let y = a.value(2);
    let limit_x = slot::get_item(c, &super::limit_reversal::field(c, &value, "limits")?, &x)?;
    let limit_y = slot::get_item(c, &super::limit_reversal::field(c, &value, "limits")?, &y)?;
    for limit in [&limit_x, &limit_y] {
        for position in [1, 2] {
            let bound = slot::get_item(c, limit, &Value::int(position))?;
            let symbols = set::from_iterable(c, set::Flavor::Set, &free_symbols(c, &bound)?)?;
            let common = set::combine(c, &symbols, "intersection", &[variables.clone()])?;
            if slot::len(c, &common)? != 0 {
                let message = if c.host.exports_containers() {
                    String::new()
                } else {
                    format!(
                        "{} could not be reordered: could not interchange the two limits specified.",
                        c.host.to_str(&value)?
                    )
                };
                return Err(NativeError::Raised {
                    module: "sympy.concrete.expr_with_intlimits",
                    class: "ReorderError",
                    args: vec![
                        value,
                        Value::str("could not interchange the two limits specified"),
                    ],
                    message,
                });
            }
        }
    }
    let mut new_limits = Vec::new();
    for (i, limit) in iter::items(c, &super::limit_reversal::field(c, &value, "limits")?)?
        .into_iter()
        .enumerate()
    {
        let i = Value::int(i as i64);
        new_limits.push(if c.host.eq(&i, &x)? {
            limit_y.clone()
        } else if c.host.eq(&i, &y)? {
            limit_x.clone()
        } else {
            limit
        });
    }
    let function = super::limit_reversal::field(c, &value, "function")?;
    if !c.host.exports_containers()
        && let Value::Expr(expr) = &value
    {
        let Node::Compound(
            kind @ (Compound::Sum
            | Compound::Product
            | Compound::Integral
            | Compound::NonElementaryIntegral),
            _,
        ) = expr.node()
        else {
            return Err(Error::Type("expected an expression with limits".into()).into());
        };
        let function = c.sympify_expr(&function)?;
        let limits = new_limits
            .iter()
            .map(|limit| c.sympify_expr(limit))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.limits_new_evaluate(
            *kind,
            &function,
            &limits,
            1,
            bela_core::parameters::evaluate(),
        )?));
    }
    let class = c.host.class_of(&value)?;
    let mut args = vec![function];
    args.extend(new_limits);
    c.call_value(&class, args)
}

crate::register_ops! { EXPRWITHINTLIMITS_REORDER, EXPRWITHINTLIMITS_REORDER_LIMIT, }
