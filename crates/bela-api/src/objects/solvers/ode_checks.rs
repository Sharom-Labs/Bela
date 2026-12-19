//! Typed ODE-check results; substitution and solving remain in ODE kernels.
use crate::objects::geometry_methods::{D, bind_function, p};
use crate::objects::{Value, indexing, to_expr};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Node, Result};
use num_traits::ToPrimitive;
use bela_solvers::ode_contract::CheckOut;
use bela_solvers::ode_contract::service;

fn expr(c: &Context, value: &Value) -> Result<Expr> {
    to_expr(c, value)?.ok_or_else(|| Error::Sympify("SympifyError: None".into()))
}
fn sequence(value: &Value) -> Option<Vec<Value>> {
    match value {
        Value::List(v) | Value::Tuple(v) | Value::SymbolicTuple(v) | Value::Set(v) => {
            Some(v.clone())
        }
        Value::Expr(e) if crate::is_tuple(e) => {
            Some(e.args().iter().cloned().map(Value::expression).collect())
        }
        _ => None,
    }
}
fn expressions(c: &Context, value: &Value) -> Result<Vec<Expr>> {
    sequence(value)
        .unwrap_or_else(|| vec![value.clone()])
        .iter()
        .map(|v| expr(c, v))
        .collect()
}
fn symbolic(c: &Context, value: Value) -> Value {
    match value {
        Value::Bool(b) => Value::expression(c.boolean(b)),
        Value::Int(n) => Value::expression(c.int(n)),
        Value::Tuple(v) => Value::SymbolicTuple(v.into_iter().map(|v| symbolic(c, v)).collect()),
        Value::List(v) => Value::List(v.into_iter().map(|v| symbolic(c, v)).collect()),
        value => value,
    }
}
fn output(value: CheckOut) -> Value {
    match value {
        CheckOut::One(pass, residual) => {
            Value::Tuple(vec![Value::Bool(pass), Value::expression(residual)])
        }
        CheckOut::IntZero => Value::Tuple(vec![Value::Bool(true), Value::Int(0)]),
        CheckOut::Many(values) => Value::List(values.into_iter().map(output).collect()),
    }
}
/// `checkodesol` of a system (SymPy defers to `checksysodesol`).
fn system(c: &Context, equations: &Value, solutions: &Value, func: &Value) -> Result<Value> {
    let functions = if matches!(func, Value::None) {
        None
    } else {
        Some(expressions(c, func)?)
    };
    let (pass, residuals) = (service()?.check_system)(
        c,
        &expressions(c, equations)?,
        &expressions(c, solutions)?,
        functions.as_deref(),
    )?;
    Ok(Value::Tuple(vec![
        Value::Bool(pass),
        Value::List(
            residuals
                .into_iter()
                .map(|e| e.map_or(Value::Int(0), Value::expression))
                .collect(),
        ),
    ]))
}
fn single(
    c: &Context,
    equation: &Value,
    solutions: &Value,
    func: &Value,
    order: &Value,
    solve: &Value,
) -> Result<Value> {
    if sequence(equation).is_some() {
        return system(c, equation, solutions, func);
    }
    let equation_expr = expr(c, equation)?;
    let function = if matches!(func, Value::None) {
        (service()?.infer_function)(c, &equation_expr, &expressions(c, solutions)?)?
    } else {
        expr(c, func)?
    };
    if !matches!(function.node(),Node::Apply(h,args) if h.is_undefined() && args.len() == 1) {
        return Err(Error::InvalidArgument(format!(
            "func must be a function of one variable, not {}",
            crate::display::to_str(&function)
        )));
    }
    if let Some(solutions_seq) = sequence(solutions) {
        // SymPy's recursive sequence branch re-infers func for each solution.
        let values = solutions_seq
            .iter()
            .map(|s| single(c, equation, s, &Value::None, order, solve))
            .collect::<Result<Vec<_>>>()?;
        return Ok(match solutions {
            Value::List(_) => Value::List(values),
            Value::Set(_) => Value::Set(values),
            Value::Expr(_) | Value::SymbolicTuple(_) => {
                Value::SymbolicTuple(vec![symbolic(c, Value::List(values))])
            }
            _ => Value::Tuple(values),
        });
    }
    let order = if matches!(order,Value::Str(s) if s == "auto") {
        None
    } else {
        Some(
            indexing::integer(order)?
                .to_usize()
                .ok_or_else(|| Error::Overflow("can't convert negative int to unsigned".into()))?,
        )
    };
    let solve = crate::objects::truth::truth(solve)?;
    (service()?.check_one)(
        c,
        &equation_expr,
        &expr(c, solutions)?,
        &function,
        order,
        solve,
    )
    .map(output)
}
pub(in crate::objects) fn call(
    c: &Context,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    let params = match name {
        "checkodesol" => vec![
            p("ode", D::Required),
            p("sol", D::Required),
            p("func", D::None),
            p("order", D::Str("auto")),
            p("solve_for_func", D::Bool(true)),
        ],
        _ => return Ok(None),
    };
    let values = bind_function(c, "checkodesol", &params, args, kw)?;
    single(
        c, &values[0], &values[1], &values[2], &values[3], &values[4],
    )
    .map(Some)
}
