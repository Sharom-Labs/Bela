//! ODE-system classification and its genuine expression-keyed result schema.
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_core::Expr;
use bela_ode::ode::systems::legacy;

pub static CLASSIFY_SYSODE: Op = Op::function(
    "classify_sysode",
    "sympy.solvers.ode.ode.classify_sysode",
    &[
        pos("eq", Ty::Any),
        opt("funcs", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    classify_sysode,
);
crate::register_ops! { CLASSIFY_SYSODE, }

fn equations(c: &Ctx<'_>, value: &Value) -> Result<Vec<Expr>> {
    match crate::context::iterable_items::iterable_items(c, value)? {
        Some(items) => items.iter().map(|v| c.sympify_expr(v)).collect(),
        None => Ok(vec![c.sympify_expr(value)?]),
    }
}
fn classify_sysode(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let equations = equations(c, &a.value(0))?;
    if equations.is_empty() {
        return Err(bela_core::Error::Index("list index out of range".into()).into());
    }
    let funcs = if a.value(1).is_none() {
        None
    } else {
        Some(self::equations(c, &a.value(1))?)
    };
    let classified =
        c.detached(|| legacy::classify_sysode_match(c.core, &equations, funcs.as_deref()))?;
    let list = |items: Vec<Expr>| Value::List(items.into_iter().map(Value::Expr).collect());
    let fields = vec![
        (
            "no_of_equation",
            Value::Int(num_bigint::BigInt::from(classified.no_of_equation).into()),
        ),
        ("eq", list(classified.eq)),
        (
            "func",
            Value::List(
                classified
                    .func
                    .into_iter()
                    .map(|mut entry| {
                        if entry.len() == 1 {
                            Value::Expr(entry.remove(0))
                        } else {
                            list(entry)
                        }
                    })
                    .collect(),
            ),
        ),
        (
            "order",
            Value::Dict(
                classified
                    .order
                    .into_iter()
                    .map(|(f, k)| {
                        (
                            Value::Expr(f),
                            Value::Int(num_bigint::BigInt::from(k).into()),
                        )
                    })
                    .collect(),
            ),
        ),
        (
            "func_coeff",
            Value::Dict(
                classified
                    .func_coeff
                    .into_iter()
                    .map(|((j, f, k), coefficient)| {
                        (
                            Value::Tuple(vec![
                                Value::Int(num_bigint::BigInt::from(j).into()),
                                Value::Expr(f),
                                Value::Int(num_bigint::BigInt::from(k).into()),
                            ]),
                            Value::Expr(coefficient),
                        )
                    })
                    .collect(),
            ),
        ),
        ("is_linear", Value::Bool(classified.is_linear)),
        (
            "type_of_equation",
            classified
                .type_of_equation
                .map(|s| Value::str(&s))
                .unwrap_or(Value::None),
        ),
    ];
    Ok(Value::Dict(
        fields
            .into_iter()
            .map(|(k, v)| (Value::str(k), v))
            .collect(),
    ))
}
