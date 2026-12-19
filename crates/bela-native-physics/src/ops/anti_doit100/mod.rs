//! Anticommutator evaluation through the two ordered operator hooks.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_physics::quantum::QArg;
use bela_physics::quantum::QRole;
const HOME: &str = "sympy.physics.quantum.anticommutator";
fn is_operator(c: &Ctx<'_>, home: &'static str, value: &Value, operator: &Value) -> Result<bool> {
    let check = base::global_value(c, home, "isinstance", Value::Builtin("_anti_isinstance100"))?;
    if matches!(check, Value::Builtin("_anti_isinstance100")) {
        Ok(c.host
            .basic_expr(value)?
            .is_some_and(|expr| bela_physics::quantum::is(&expr, QRole::Operator)))
    } else {
        c.truthy(&base::construct(
            c,
            &check,
            vec![value.clone(), operator.clone()],
            vec![],
        )?)
    }
}
fn option(c: &Ctx<'_>, value: &Value) -> Result<QArg> {
    Ok(match value {
        Value::None => QArg::None,
        Value::Bool(value) => QArg::Bool(*value),
        Value::Str(value) => QArg::Str(value.to_string()),
        Value::Float(value) => QArg::Float(*value),
        Value::List(values) | Value::Tuple(values) => QArg::List(
            values
                .iter()
                .map(|v| option(c, v))
                .collect::<Result<Vec<_>>>()?,
        ),
        _ => QArg::Expr(c.sympify_expr(value)?),
    })
}
fn hook(c: &Ctx<'_>, value: &Value, other: &Value, a: &Args, name: &str) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::call_kw(c, value, name, vec![other.clone()], a.varkw.clone());
    }
    let receiver = c.sympify_expr(value)?;
    let other = QArg::Expr(c.sympify_expr(other)?);
    let options = a
        .varkw
        .iter()
        .map(|(name, value)| Ok((name.clone(), option(c, value)?)))
        .collect::<Result<Vec<_>>>()?;
    match c.core.q_method(&receiver, name, &[other], &options) {
        Some(Ok(QArg::Expr(expr))) => Ok(Value::Expr(expr)),
        Some(Ok(QArg::None)) => Ok(Value::None),
        Some(Ok(_)) => Err(bela_core::Error::Unsupported(
            "nonexpression native anticommutator hook result".into(),
        )
        .into()),
        Some(Err(error)) => Err(error.into()),
        None => Err(bela_core::Error::NotImplemented(String::new()).into()),
    }
}
fn evaluate(c: &Ctx<'_>, value: &Value, a: &Args) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::call_kw(c, value, "doit", vec![], a.varkw.clone());
    }
    if let Some(expr) = c.host.basic_expr(value)? {
        if matches!(
            expr.node(),
            bela_core::Node::Add(_) | bela_core::Node::Mul(_)
        ) {
            if let Some((_, deep)) = a.varkw.iter().find(|(name, _)| name == "deep")
                && !c.truthy(deep)?
            {
                return Ok(Value::Expr(match expr.node() {
                    bela_core::Node::Add(_) => c.core.add(expr.args().iter().cloned())?,
                    bela_core::Node::Mul(_) => c.core.mul(expr.args().iter().cloned())?,
                    _ => unreachable!("checked associative expression"),
                }));
            }
        }
        return Ok(Value::Expr(c.core.doit(&expr)?));
    }
    attr::call_kw(c, value, "doit", vec![], a.varkw.clone())
}
fn catches(c: &Ctx<'_>, home: &'static str, error: &crate::NativeError) -> Result<bool> {
    let class = base::global_value(
        c,
        home,
        "NotImplementedError",
        Value::Builtin("NotImplementedError"),
    )?;
    let class = if matches!(class, Value::Builtin("NotImplementedError")) {
        Value::Class("NotImplementedError".into())
    } else {
        class
    };
    c.host.exception_matches(error, &class)
}
fn arguments(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(expr) = c.host.basic_expr(value)?
    {
        return Ok(Value::Tuple(
            expr.args().iter().cloned().map(Value::Expr).collect(),
        ));
    }
    attr::get(c, value, "args")
}
pub fn evaluate_commutator(c: &Ctx<'_>, a: &Args, home: &'static str, anti: bool) -> Result<Value> {
    let name = if anti {
        "_eval_anticommutator"
    } else {
        "_eval_commutator"
    };
    let operator = base::global_value(
        c,
        "sympy.physics.quantum.operator",
        "Operator",
        Value::Class("Operator".into()),
    )?;
    let value = a.value(0);
    let left = slot::get_item(c, &arguments(c, &value)?, &Value::int(0))?;
    let right = slot::get_item(c, &arguments(c, &value)?, &Value::int(1))?;
    if is_operator(c, home, &left, &operator)? && is_operator(c, home, &right, &operator)? {
        let comm = match hook(c, &left, &right, a, name) {
            Ok(value) => value,
            Err(error) => {
                if !catches(c, home, &error)? {
                    return Err(error);
                }
                let reversed = hook(c, &right, &left, a, name).and_then(|value| {
                    if anti {
                        Ok(value)
                    } else {
                        c.host.mul(c.core, &Value::int(-1), &value)
                    }
                });
                match reversed {
                    Ok(value) => value,
                    Err(error) => {
                        if !catches(c, home, &error)? {
                            return Err(error);
                        }
                        Value::None
                    }
                }
            }
        };
        if !c.host.same_object(&comm, &Value::None) {
            return evaluate(c, &comm, a);
        }
    }
    let ab = c.host.mul(c.core, &left, &right)?;
    let ba = c.host.mul(c.core, &right, &left)?;
    let sum = crate::raw_ops::binary(
        c,
        if anti {
            crate::Arith::Add
        } else {
            crate::Arith::Sub
        },
        &ab,
        &ba,
    )?;
    evaluate(c, &sum, a)
}
fn doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    evaluate_commutator(c, a, HOME, true)
}
pub static ANTICOMMUTATOR_DOIT: Op = Op::method(
    "AntiCommutator.doit",
    "sympy.physics.quantum.anticommutator.AntiCommutator.doit",
    "AntiCommutator",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    doit,
)
.borrow_objects();
crate::register_ops! { ANTICOMMUTATOR_DOIT }
