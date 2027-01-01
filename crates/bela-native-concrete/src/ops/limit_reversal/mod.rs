//! Discrete limit lookup and Karr reversal of sums and products.

use crate::object::{attr, iter, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, NativeError, Result, Value};
use bela_core::{Compound, Node};

pub static SUM_REVERSE_ORDER: Op = Op::method(
    "Sum.reverse_order",
    "sympy.concrete.summations.Sum.reverse_order",
    "Sum",
    &[pos("self", Ty::Any), varargs("indices", Ty::Any)],
    Ty::Any,
    reverse_order,
)
.borrow_objects();
pub static PRODUCT_REVERSE_ORDER: Op = Op::method(
    "Product.reverse_order",
    "sympy.concrete.products.Product.reverse_order",
    "Product",
    &[pos("expr", Ty::Any), varargs("indices", Ty::Any)],
    Ty::Any,
    reverse_order,
)
.borrow_objects();
pub static EXPRWITHINTLIMITS_INDEX: Op = Op::method(
    "ExprWithIntLimits.index",
    "sympy.concrete.expr_with_intlimits.ExprWithIntLimits.index",
    "ExprWithIntLimits",
    &[pos("expr", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    limit_index,
)
.borrow_objects();

fn limit_index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let limits = iter::items(c, &field(c, &value, "limits")?)?;
    let variables = limits
        .iter()
        .map(|limit| slot::get_item(c, limit, &Value::int(0)))
        .collect::<Result<Vec<_>>>()?;
    let mut count = 0;
    for variable in &variables {
        if c.host.eq(variable, &a.value(1))? {
            count += 1;
        }
    }
    if count != 1 {
        return Err(NativeError::raised(
            c,
            "builtins",
            "ValueError",
            vec![
                value,
                Value::str("Number of instances of variable not equal to one"),
            ],
        ));
    }
    for (i, variable) in variables.iter().enumerate() {
        if c.host.eq(variable, &a.value(1))? {
            return Ok(Value::int(i as i64));
        }
    }
    Err(
        bela_core::Error::InvalidArgument(format!("{} is not in list", c.host.repr(&a.value(1))?))
            .into(),
    )
}

fn reverse_order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let int_class = c
        .host
        .module_value("builtins", "int", Value::Class("builtins.int".into()))?;
    let mut positions = Vec::new();
    for index in &a.varargs {
        let is_int = if c.host.exports_containers() {
            c.host.instance_of(index, &int_class)?
        } else {
            matches!(index, Value::Int(_) | Value::Bool(_))
        };
        positions.push(if is_int {
            index.clone()
        } else if matches!(value, Value::Expr(_)) {
            c.host.call_operation(
                c,
                &EXPRWITHINTLIMITS_INDEX,
                vec![value.clone(), index.clone()],
            )?
        } else {
            attr::call(c, &value, "index", vec![index.clone()])?
        });
    }
    let one = Value::int(1);
    let mut sign = 1;
    let mut limits = Vec::new();
    for (i, limit) in iter::items(c, &field(c, &value, "limits")?)?
        .into_iter()
        .enumerate()
    {
        let mut reverse = false;
        for position in &positions {
            if c.host.eq(position, &Value::int(i as i64))? {
                reverse = true;
                break;
            }
        }
        limits.push(if reverse {
            sign = -sign;
            Value::Tuple(vec![
                slot::get_item(c, &limit, &Value::int(0))?,
                arithmetic(c, "+", &slot::get_item(c, &limit, &Value::int(2))?, &one)?,
                arithmetic(c, "-", &slot::get_item(c, &limit, &Value::int(1))?, &one)?,
            ])
        } else {
            limit
        });
    }
    let function = field(c, &value, "function")?;
    let product = a.op.name == "Product.reverse_order";
    let function = if product {
        arithmetic(c, "**", &function, &Value::int(sign))?
    } else {
        arithmetic(c, "*", &Value::int(sign), &function)?
    };
    if matches!(value, Value::Expr(_)) {
        let function = c.sympify_expr(&function)?;
        let limits = limits
            .iter()
            .map(|limit| c.sympify_expr(limit))
            .collect::<Result<Vec<_>>>()?;
        let kind = if product {
            Compound::Product
        } else {
            Compound::Sum
        };
        return Ok(Value::Expr(c.core.limits_new_evaluate(
            kind,
            &function,
            &limits,
            1,
            bela_core::parameters::evaluate(),
        )?));
    }
    let (module, name) = if product {
        ("sympy.concrete.products", "Product")
    } else {
        ("sympy.concrete.summations", "Sum")
    };
    let class = c
        .host
        .module_value(module, name, Value::Class(name.into()))?;
    let mut args = vec![function];
    args.extend(limits);
    c.call_value(&class, args)
}

crate::register_ops! { SUM_REVERSE_ORDER, PRODUCT_REVERSE_ORDER, EXPRWITHINTLIMITS_INDEX, }

fn arithmetic(c: &Ctx<'_>, op: &str, left: &Value, right: &Value) -> Result<Value> {
    if let Some(value) = c.host.binary_operator(op, left, right)? {
        return Ok(value);
    }
    match op {
        "+" => c.host.add(c.core, vec![left.clone(), right.clone()]),
        "-" => {
            let negative = c.host.mul(c.core, &Value::int(-1), right)?;
            c.host.add(c.core, vec![left.clone(), negative])
        }
        "*" => c.host.mul(c.core, left, right),
        "**" => {
            let (left, right) = (c.sympify_expr(left)?, c.sympify_expr(right)?);
            Ok(Value::Expr(if bela_core::parameters::evaluate() {
                c.core.pow(&left, &right)?
            } else {
                c.core.pow_unevaluated(&left, &right)?
            }))
        }
        _ => Err(bela_core::Error::Type(format!("unsupported operator {op}")).into()),
    }
}

pub fn field(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    if let Value::Expr(expr) = value
        && matches!(
            expr.node(),
            Node::Compound(
                Compound::Sum
                    | Compound::Product
                    | Compound::Integral
                    | Compound::NonElementaryIntegral,
                _
            )
        )
    {
        return Ok(match name {
            "function" => Value::Expr(expr.args()[0].clone()),
            "limits" => Value::Tuple(expr.args()[1..].iter().cloned().map(Value::Expr).collect()),
            _ => return attr::get(c, value, name),
        });
    }
    if matches!(value, Value::Foreign(_)) {
        c.host.borrow_attr(value, name)
    } else {
        attr::get(c, value, name)
    }
}
