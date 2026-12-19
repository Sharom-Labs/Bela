//! Native numeric ODE solutions: `ode.numeric_solution(f, over=(a, b),
//! given={f(a): ...})`. The equations are reduced and compiled, and the
//! system integrated, by `bela-ode-numeric`; this module reads the
//! arguments and wraps each unknown's solution as a `Function` value.
mod function;

use std::sync::Arc;

use bela_ball_eval::evaluate_at;
use bela_core::function::FunctionHead;
use bela_core::raw::FunctionRef;
use bela_core::raw::as_function_class;
use bela_core::{Compound, Context, Error, Expr, Node};
use bela_ode_numeric::{Condition, Method, Options, reduce, solve};

use crate::op::{BindPolicy, Lit, Op, Ty, kwonly, pos, posonly};
use crate::{Args, Ctx, Items, Result, Value};

pub use function::NUMERIC_SOLUTION;

pub static NUMERIC_SOLUTION_OP: Op = Op::function(
    "native.numeric_solution",
    "sympy_bela.Expression.numeric_solution",
    &[
        posonly("e", Ty::Any),
        pos("f", Ty::Any),
        kwonly("over", Ty::Any, Lit::None),
        kwonly("given", Ty::Any, Lit::None),
        kwonly("tolerance", Ty::Any, Lit::None),
        kwonly("method", Ty::Any, Lit::None),
        kwonly("certified", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    run,
)
.bind_policy(BindPolicy {
    diagnostic_name: Some("numeric_solution"),
});
crate::register_ops! { NUMERIC_SOLUTION_OP }

fn invalid(s: impl Into<String>) -> Error {
    Error::InvalidArgument(s.into())
}

fn expression(c: &Context, v: &Value) -> bela_core::Result<Expr> {
    match v {
        Value::Expr(e) if e.context().ptr_eq(c) => Ok(e.clone()),
        Value::Expr(_) => Err(Error::ContextMismatch),
        Value::Int(n) => Ok(c.integer(n.clone())),
        Value::Float(x) if x.is_finite() => Ok(c.float(*x)),
        _ => Err(Error::Type(
            "numeric_solution requires symbolic expressions or finite real numbers".into(),
        )),
    }
}

/// A finite real number from a constant expression.
fn real(c: &Context, v: &Value, what: &str) -> bela_core::Result<(Expr, f64)> {
    let e = expression(c, v)?;
    let x = evaluate_at(&e, 128)
        .map(|b| b.midpoint().round_f64())
        .map_err(|err| invalid(format!("{what} must be a finite real number: {err}")))?;
    if !x.is_finite() {
        return Err(invalid(format!("{what} must be a finite real number")));
    }
    Ok((e, x))
}

fn seq(value: &Value) -> Option<&[Value]> {
    match value {
        Value::List(xs) | Value::Tuple(xs) => Some(xs),
        _ => None,
    }
}

/// The receiver as expressions equal to zero; a conjunction is a system.
fn equations(c: &Context, receiver: &Value) -> bela_core::Result<Vec<Expr>> {
    if seq(receiver).is_some() {
        return Err(Error::Type(
            "a system of equations is a conjunction (eq1 & eq2), not a list".into(),
        ));
    }
    let e = expression(c, receiver)?;
    let parts = match e.node() {
        Node::Compound(Compound::And, args) => args.to_vec(),
        _ => vec![e],
    };
    parts
        .into_iter()
        .map(|p| match p.node() {
            Node::Compound(Compound::Equality, args) if args.len() == 2 => {
                c.sub(&args[0], &args[1])
            }
            _ => Ok(p),
        })
        .collect()
}

fn unknown(c: &Ctx<'_>, v: &Value) -> Result<FunctionHead> {
    let head = match v {
        Value::Expr(e) => match (e.node(), as_function_class(e)) {
            (Node::Apply(h, _), _) | (_, Some(FunctionRef::Head(h))) => Some(h.clone()),
            _ => None,
        },
        // A function class of the host (`Function("f")`).
        v => match c.host.function_reference(v)? {
            Some(FunctionRef::Head(h)) => Some(h),
            _ => None,
        },
    };
    head.ok_or_else(|| {
        Error::Type("numeric_solution solves for unknown functions, such as f or f(t)".into())
            .into()
    })
}

fn not_yet(what: &str, issue: &str) -> Error {
    Error::NotImplemented(format!(
        "numeric_solution does not support {what} yet (tracked as {issue})"
    ))
}

fn run(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let core = c.core;
    match args.value(6) {
        Value::Bool(false) => (),
        Value::Bool(true) => {
            return Err(not_yet(
                "certified=True (validated Taylor-model enclosures)",
                "T0375",
            )
            .into());
        }
        _ => return Err(Error::Type("certified must be True or False".into()).into()),
    }
    let method = match args.value(5) {
        Value::None => Method::Auto,
        v => match c.string_value(&v).as_deref() {
            Some("auto") => Method::Auto,
            // The category hints name our current best algorithm of that kind.
            Some("nonstiff" | "dormand_prince45") => Method::Explicit,
            Some("stiff" | "rosenbrock23") => Method::Implicit,
            name => {
                // Name the value the caller passed (its text, for a string).
                let given = match name {
                    Some(name) => format!("'{name}'"),
                    None => "(not a string)".to_owned(),
                };
                return Err(invalid(format!(
                    "unknown method {given}; valid: 'auto', 'nonstiff', 'stiff', 'dormand_prince45', 'rosenbrock23'"
                ))
                .into());
            }
        },
    };
    let equations = equations(core, &args.value(0))?;
    let f = args.value(1);
    let system = seq(&f).is_some();
    let unknowns = seq(&f)
        .unwrap_or(std::slice::from_ref(&f))
        .iter()
        .map(|v| unknown(c, v))
        .collect::<Result<Vec<_>>>()?;
    let over = super::find_root::over_value(core, &args.value(2))?;
    let Some([a, b]) = super::find_root::interval_ends(&over)? else {
        return Err(invalid(
            "over= must give the interval as two real endpoints or an Interval, such as over=(0, 10)",
        )
        .into());
    };
    let ((a_expr, a), (b_expr, b)) = (real(core, &a, "over=")?, real(core, &b, "over=")?);
    if !(a < b) {
        return Err(invalid("over= needs a start below its end").into());
    }
    let Some(Items::Mapping(given)) = c.items(&args.value(3))? else {
        return Err(invalid("given= must map initial values, such as given={f(0): 1}").into());
    };
    let tolerance = match args.value(4) {
        Value::None => Options::default().tolerance,
        v => real(core, &v, "tolerance=")?.1,
    };
    let reduced = reduce(&equations, &unknowns)?;
    let mut start = None;
    let mut y0 = vec![None; reduced.dim()];
    for (key, value) in &given {
        let key = expression(core, key)?;
        let condition = Condition::parse(&key, &unknowns)?;
        let at = real(
            core,
            &Value::Expr(condition.at.clone()),
            "a condition's point",
        )?
        .1;
        let value = real(core, value, "an initial value")?.1;
        match start {
            None if at == a || at == b => start = Some(at),
            None => {
                return Err(not_yet(
                    "conditions inside the interval (give them at an end of over=)",
                    "T0374",
                )
                .into());
            }
            Some(s) if s != at => {
                return Err(not_yet(
                    "boundary-value problems (conditions at both ends of over=)",
                    "T0374",
                )
                .into());
            }
            Some(_) => (),
        }
        let Some(i) = reduced.index(condition.unknown, condition.order) else {
            return Err(invalid(format!(
                "{key} is not an initial value: the equation for {} has order {}",
                unknowns[condition.unknown].name(),
                reduced.orders[condition.unknown]
            ))
            .into());
        };
        if y0[i].replace(value).is_some() {
            return Err(invalid(format!("{key} is given twice")).into());
        }
    }
    let Some(start) = start else {
        return Err(invalid("given= needs the initial values").into());
    };
    let missing = function::missing(&reduced, &unknowns, &y0, start);
    if !missing.is_empty() {
        return Err(invalid(format!("missing initial values: {}", missing.join(", "))).into());
    }
    let y0: Vec<f64> = y0.into_iter().map(|v| v.unwrap_or_default()).collect();
    let end = if start == a { b } else { a };
    let solution = c.detached(|| {
        solve(
            &reduced.rhs(),
            start,
            end,
            &y0,
            Options {
                tolerance,
                method,
                ..Options::default()
            },
        )
    })?;
    let domain = core.interval(&a_expr, &b_expr, false, false)?;
    let shared = Arc::new(function::Shared {
        names: unknowns.iter().map(|u| u.name().to_owned()).collect(),
        reduced,
        solution,
        domain,
    });
    let mut views = (0..unknowns.len()).map(|k| function::value(&shared, k, 0));
    // A system answers like `solve`: a dict keyed by the unknowns as given.
    Ok(if system {
        let keys = seq(&f).expect("a system").iter().cloned();
        Value::Dict(keys.zip(views).collect())
    } else {
        views.next().expect("one unknown")
    })
}
