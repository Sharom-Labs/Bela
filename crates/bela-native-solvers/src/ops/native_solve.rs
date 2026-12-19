//! Bind ordered systems to the same exact solve engine on Python and C.
use bela_core::{Error, Expr};
use bela_evidence::Evidence;
use bela_solvers::native_system;

use crate::op::{Lit, Op, Ty, kwonly, pos};
use crate::{Args, Ctx, NativeError, Result, Value};

pub static SOLVE: Op = Op::function(
    "native.solve",
    "sympy_bela.solve",
    &[
        pos("equation", Ty::Any),
        pos("variable", Ty::Any),
        kwonly("minimum_evidence", Ty::Str, Lit::Str("proved")),
    ],
    Ty::Any,
    run,
);
crate::register_ops! { SOLVE }

fn expressions(c: &Ctx<'_>, values: &[Value]) -> Result<Vec<Expr>> {
    values
        .iter()
        .map(|v| match v {
            Value::Expr(_) | Value::Int(_) => c.convert(v),
            _ => Err(
                Error::Type("solve requires symbolic expressions or exact integers".into()).into(),
            ),
        })
        .collect()
}

fn tuple(xs: impl IntoIterator<Item = Expr>) -> Value {
    Value::Tuple(xs.into_iter().map(Value::Expr).collect())
}

fn failure(e: Error) -> NativeError {
    if let Error::NoConvergence(message) = e {
        NativeError::Raised {
            module: "sympy_bela._errors",
            class: "SolutionNotFound",
            args: vec![Value::str(&message)],
            message,
        }
    } else {
        e.into()
    }
}

fn run(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    c.string_value(&args.value(2))
        .and_then(|s| s.parse::<Evidence>().ok())
        .ok_or_else(|| Error::InvalidArgument("unknown evidence level".into()))?;
    let equation = args.value(0);
    let variable = args.value(1);
    let eqs = match &equation {
        Value::List(xs) | Value::Tuple(xs) => expressions(c, xs)?,
        value => expressions(c, std::slice::from_ref(value))?,
    };
    let vars = match &variable {
        Value::List(xs) | Value::Tuple(xs) => expressions(c, xs)?,
        _ => {
            return Err(Error::Type(
                "system solve requires an ordered list or tuple of unknowns".into(),
            )
            .into());
        }
    };
    let result = c
        .detached(|| native_system::solve(c.core, &eqs, &vars))
        .map_err(failure)?;
    let free = result.free_unknowns;
    let maps = result
        .rows
        .into_iter()
        .map(|row| {
            Value::Dict(
                vars.iter()
                    .cloned()
                    .zip(row)
                    .filter(|(x, _)| !free.contains(x))
                    .map(|(x, y)| (Value::Expr(x), Value::Expr(y)))
                    .collect(),
            )
        })
        .collect::<Vec<_>>();
    let infinite = !free.is_empty();
    let general = if infinite {
        maps[0].clone()
    } else {
        Value::None
    };
    let fields = [
        ("equations", tuple(result.equations)),
        ("unknowns", tuple(vars)),
        ("free_unknowns", tuple(free)),
        ("introduced_symbols", Value::Tuple(vec![])),
        ("condition", Value::Bool(true)),
        ("definedness", Value::Bool(true)),
        ("is_complete", Value::Bool(true)),
        ("is_finite", Value::Bool(!infinite)),
        ("domain", Value::Expr(result.domain)),
        ("solution_set", Value::Expr(result.solution_set)),
        ("general_solution", general),
        ("rows", Value::Tuple(if infinite { vec![] } else { maps })),
    ];
    Ok(Value::Dict(
        fields
            .into_iter()
            .map(|(k, v)| (Value::str(k), v))
            .collect(),
    ))
}
