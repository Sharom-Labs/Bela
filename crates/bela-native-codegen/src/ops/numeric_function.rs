//! `e.numeric_function(*variables, backend="numpy")`: checks the request and
//! returns its parts. The Python adapter turns them into a callable that runs
//! on the named library; the default never depends on what is installed.
use crate::bind::Args;
use crate::op::{BindPolicy, Lit, Op, Ty, kwonly, posonly, varargs};
use crate::{Ctx, Result, Value};
use bela_core::{Context, Error, Expr, Node};

/// The libraries a numeric function can run on. `"sympy_bela"` is the compiled
/// evaluator (offered, not the default).
pub const BACKENDS: &[&str] = &["numpy", "python_math", "mpmath", "jax", "sympy_bela"];

pub static NUMERIC_FUNCTION: Op = Op::function(
    "native.numeric_function",
    "sympy_bela.Expression.numeric_function",
    &[
        posonly("e", Ty::Any),
        varargs("variables", Ty::Any),
        kwonly("backend", Ty::Str, Lit::Str("numpy")),
    ],
    Ty::Any,
    run,
)
.bind_policy(BindPolicy {
    diagnostic_name: Some("numeric_function"),
});

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

fn expression(c: &Context, v: &Value) -> bela_core::Result<Expr> {
    match v {
        // Defined functions (haversine, formula functions) are evaluated
        // through their definitions, in their numerically stable forms.
        Value::Expr(e) if e.context().ptr_eq(c) => c.unfold_all_definitions(e),
        Value::Expr(_) => Err(Error::ContextMismatch),
        Value::Int(n) => Ok(c.integer(n.clone())),
        Value::Float(x) if x.is_finite() => Ok(c.float(*x)),
        _ => Err(Error::Type("numeric_function() needs an expression".into())),
    }
}

fn free_symbols(e: &Expr) -> Vec<Expr> {
    let mut pending = vec![e.clone()];
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    while let Some(e) = pending.pop() {
        if !seen.insert(e.clone()) {
            continue;
        }
        if matches!(e.node(), Node::Symbol(_)) {
            out.push(e);
        } else {
            pending.extend(e.args().iter().cloned());
        }
    }
    out
}

/// Check that the variables are distinct symbols covering every free symbol
/// and that the backend is known.
pub fn check(e: &Expr, variables: &[Expr], backend: &str) -> bela_core::Result<()> {
    if !BACKENDS.contains(&backend) {
        return Err(invalid(format!(
            "unknown backend {backend:?}; use one of {}",
            BACKENDS.join(", ")
        )));
    }
    for (i, v) in variables.iter().enumerate() {
        if !matches!(v.node(), Node::Symbol(_)) {
            return Err(invalid(format!("variables must be symbols, not {v}")));
        }
        if variables[..i].contains(v) {
            return Err(invalid(format!("variable {v} is listed twice")));
        }
    }
    if let Some(x) = free_symbols(e).into_iter().find(|x| !variables.contains(x)) {
        return Err(invalid(format!(
            "{x} is a free symbol but not a variable; list it or substitute a value"
        )));
    }
    Ok(())
}

fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expression(c.core, &a.value(0))?;
    let variables = a
        .varargs
        .iter()
        .map(|v| expression(c.core, v))
        .collect::<bela_core::Result<Vec<_>>>()?;
    let backend = c
        .string_value(&a.value(2))
        .ok_or_else(|| Error::Type("backend must be a string".into()))?;
    check(&e, &variables, &backend)?;
    Ok(Value::Dict(vec![
        (Value::str("expression"), Value::Expr(e)),
        (
            Value::str("variables"),
            Value::Tuple(variables.into_iter().map(Value::Expr).collect()),
        ),
        (Value::str("backend"), Value::str(&backend)),
    ]))
}

/// `T.numeric_function(*variables, backend="numpy")`: the transform's
/// formulas for points, vectors and normals in fresh coordinate symbols,
/// checked as one expression would be. A chain composes before it gets
/// here, so each kind compiles into one kernel.
pub static TRANSFORM_NUMERIC_FUNCTION: Op = Op::method(
    "NativeAffineTransform.numeric_function",
    "sympy_bela.ext.native.AffineTransform.numeric_function",
    "NativeAffineTransform",
    &[
        posonly("self", Ty::Basic),
        varargs("variables", Ty::Any),
        kwonly("backend", Ty::Str, Lit::Str("numpy")),
    ],
    Ty::Any,
    transform_run,
);
crate::register_ops! { NUMERIC_FUNCTION, TRANSFORM_NUMERIC_FUNCTION }

fn transform_run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Value::Expr(t) = a.value(0) else {
        return Err(Error::Type("numeric_function() needs a transform".into()).into());
    };
    let variables = a
        .varargs
        .iter()
        .map(|v| expression(c.core, v))
        .collect::<bela_core::Result<Vec<_>>>()?;
    let backend = c
        .string_value(&a.value(2))
        .ok_or_else(|| Error::Type("backend must be a string".into()))?;
    let kernel = bela_vector_core::transforms::numeric_kernel(c.core, &t)?;
    let all: Vec<Expr> = [&kernel.points, &kernel.vectors, &kernel.normals]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    let arguments: Vec<Expr> = variables
        .iter()
        .chain(&kernel.coordinates)
        .cloned()
        .collect();
    check(&c.core.tuple(&all)?, &arguments, &backend)?;
    let tuple = |xs: &[Expr]| Value::Tuple(xs.iter().cloned().map(Value::Expr).collect());
    Ok(Value::Dict(vec![
        (
            Value::str("points"),
            Value::Expr(c.core.tuple(&kernel.points)?),
        ),
        (
            Value::str("vectors"),
            Value::Expr(c.core.tuple(&kernel.vectors)?),
        ),
        (
            Value::str("normals"),
            Value::Expr(c.core.tuple(&kernel.normals)?),
        ),
        (Value::str("variables"), tuple(&variables)),
        (Value::str("coordinates"), tuple(&kernel.coordinates)),
        (Value::str("backend"), Value::str(&backend)),
    ]))
}
