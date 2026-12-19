//! Sampled statistical query composition. The service object supplies live
//! expectation/density callbacks; sampling backends and their kwargs stay opaque.
use crate::object::{attr, base};
use crate::op::pos;
use crate::raw_ops::{binary, negate, true_divide};
use crate::{Args, Arith, Ctx, Op, Result, Ty, Value};

fn method(c: &Ctx<'_>, receiver: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    let function = attr::get(c, receiver, name)?;
    c.host.call_kw_preserving(&function, args, vec![])
}
fn call(c: &Ctx<'_>, service: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    method(
        c,
        service,
        "_call",
        vec![Value::str(name), Value::Tuple(args)],
    )
}
fn centered(c: &Ctx<'_>, service: &Value, x: &Value) -> Result<Value> {
    let expectation = call(c, service, "E", vec![x.clone()])?;
    binary(c, Arith::Sub, x, &expectation)
}
fn global(c: &Ctx<'_>, module: &str, name: &str, args: Vec<Value>) -> Result<Value> {
    let function = base::global_value(c, module, name, Value::Class(name.into()))?;
    c.host.call_kw_preserving(&function, args, vec![])
}
fn query(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.string(&a.value(0), "name")?;
    let args = c.host.tuple_items(&a.value(1))?;
    let service = a.value(2);
    match name.as_str() {
        "covariance" => {
            let left = centered(c, &service, &args[0])?;
            let right = centered(c, &service, &args[1])?;
            let product = binary(c, Arith::Mul, &left, &right)?;
            call(c, &service, "E", vec![product])
        }
        "correlation" => {
            let covariance = call(
                c,
                &service,
                "covariance",
                vec![args[0].clone(), args[1].clone()],
            )?;
            let sx = call(c, &service, "std", vec![args[0].clone()])?;
            let sy = call(c, &service, "std", vec![args[1].clone()])?;
            true_divide(c, &covariance, &binary(c, Arith::Mul, &sx, &sy)?)
        }
        "factorial_moment" => {
            let factorial = global(
                c,
                "sympy.functions",
                "FallingFactorial",
                vec![args[0].clone(), args[1].clone()],
            )?;
            call(c, &service, "E", vec![factorial])
        }
        "coskewness" => {
            let first = centered(c, &service, &args[0])?;
            let second = centered(c, &service, &args[1])?;
            let pair = binary(c, Arith::Mul, &first, &second)?;
            let third = centered(c, &service, &args[2])?;
            let product = binary(c, Arith::Mul, &pair, &third)?;
            let numerator = call(c, &service, "E", vec![product])?;
            let first = call(c, &service, "std", vec![args[0].clone()])?;
            let second = call(c, &service, "std", vec![args[1].clone()])?;
            let pair = binary(c, Arith::Mul, &first, &second)?;
            let third = call(c, &service, "std", vec![args[2].clone()])?;
            true_divide(c, &numerator, &binary(c, Arith::Mul, &pair, &third)?)
        }
        "entropy" => {
            let density = call(c, &service, "density", vec![args[0].clone()])?;
            let keyword = method(c, &service, "_keyword", vec![Value::str("b")])?;
            let keyword = c.host.tuple_items(&keyword)?;
            let base = if c.host.truthy(&keyword[0])? {
                keyword[1].clone()
            } else {
                base::global_value(
                    c,
                    "sympy.core",
                    "E",
                    Value::Expr(c.core.special(bela_core::Special::E)),
                )?
            };
            let log = base::global_value(c, "sympy.functions", "log", Value::Class("log".into()))?;
            let values = method(c, &density, "values", vec![])?;
            let iterator = c.host.iterator(&values)?;
            let mut total = Value::int(0);
            while let Some(probability) = c.host.next_object(&iterator)? {
                // Unary minus is evaluated before the log callback in Python.
                let negative = negate(c, &probability)?;
                let logarithm =
                    c.host
                        .call_kw_preserving(&log, vec![probability, base.clone()], vec![])?;
                let term = binary(c, Arith::Mul, &negative, &logarithm)?;
                total = binary(c, Arith::Add, &total, &term)?;
            }
            Ok(total)
        }
        _ => Err(bela_core::Error::InvalidArgument(format!("no sampled query {name}")).into()),
    }
}

pub static SAMPLED_QUERY: Op = Op::function(
    "_st1_sampled_query",
    "sympy_bela._runtime._st1_sampled_query",
    &[
        pos("name", Ty::Str),
        pos("args", Ty::Any),
        pos("services", Ty::Any),
    ],
    Ty::Any,
    query,
)
.borrow_objects();
crate::register_ops! { SAMPLED_QUERY }
