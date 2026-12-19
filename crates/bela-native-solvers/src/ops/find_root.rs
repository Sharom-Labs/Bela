//! Native numeric root search: `e.find_root(x, over=...)` or `start=`.
//! This does not register `nsolve` aliases; SymPy's `nsolve` is unchanged.
mod bracket;
mod newton;

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use bela_ball::{Ball, Dyadic};
use bela_ball_eval::{evaluate_at, evaluate_bound_at};
use bela_core::{Compound, Context, Error, Expr, Func, Integer, Node, Special};
use bela_solvers::nsolve::{NsolveArgs, NsolveContext};

use crate::context::Items;
use crate::op::{BindPolicy, Lit, Op, Ty, kwonly, pos, posonly};
use crate::ops::numeric::{NumericValue, ROOT_DIGITS};
use crate::{Args, Ctx, Result, Value};

pub static FIND_ROOT: Op = Op::function(
    "native.find_root",
    "sympy_bela.Expression.find_root",
    &[
        posonly("e", Ty::Any),
        pos("variable", Ty::Any),
        kwonly("over", Ty::Any, Lit::None),
        kwonly("start", Ty::Any, Lit::None),
        kwonly("method", Ty::Any, Lit::Str("auto")),
        kwonly("tolerance", Ty::Any, Lit::None),
        kwonly("budget", Ty::Any, Lit::Int(128)),
    ],
    Ty::Any,
    run,
)
.bind_policy(BindPolicy {
    diagnostic_name: Some("find_root"),
});
crate::register_ops! { FIND_ROOT }

fn invalid(s: impl Into<String>) -> Error {
    Error::InvalidArgument(s.into())
}

/// The search could not produce a root ("couldn't do it", as opposed to an
/// ill-formed request): `SolutionNotFound`, with the best enclosure found
/// (when there is one) as its partial result.
fn not_found(e: Error, partial: Option<Value>) -> crate::NativeError {
    match e {
        Error::NoConvergence(message) => {
            let mut args = vec![Value::str(&message)];
            args.extend(partial);
            crate::NativeError::Raised {
                module: "sympy_bela._errors",
                class: "SolutionNotFound",
                args,
                message,
            }
        }
        e => e.into(),
    }
}

/// How a root was found: `method`, `iterations` (None for open searches),
/// the `residual` bound and whether the value is `certified`.
fn evidence(method: &str, iterations: Option<usize>, residual: Value, certified: bool) -> Value {
    Value::Dict(vec![
        (Value::str("method"), Value::str(method)),
        (
            Value::str("iterations"),
            iterations.map_or(Value::None, |n| Value::int_u64(n as u64)),
        ),
        (Value::str("residual"), residual),
        (Value::str("certified"), Value::Bool(certified)),
    ])
}

/// `over=` as an expression when it is a native set value (the native
/// `Interval(1, 2)`), else unchanged.
pub(crate) fn over_value(c: &Context, value: &Value) -> bela_core::Result<Value> {
    if matches!(value, Value::Payload(_) | Value::Shared(_))
        && let Some(e) = value.to_expr()
    {
        return Ok(Value::Expr(c.import(&e)?));
    }
    Ok(value.clone())
}

/// `over=`: two endpoints, or a closed `Interval` with finite endpoints.
/// An interval with an open end is an error: the search and the integrator
/// both use the endpoints themselves.
pub(crate) fn interval_ends(value: &Value) -> bela_core::Result<Option<[Value; 2]>> {
    if let Value::Expr(e) = value
        && let Node::Compound(Compound::Interval, args) = e.node()
        && args.len() >= 2
    {
        let closed = args[2..]
            .iter()
            .all(|open| open == &e.context().boolean(false));
        if !closed {
            return Err(invalid("over= must be a closed interval"));
        }
        return Ok(Some([
            Value::Expr(args[0].clone()),
            Value::Expr(args[1].clone()),
        ]));
    }
    Ok(match seq(value) {
        Some([a, b]) => Some([a.clone(), b.clone()]),
        _ => None,
    })
}

fn expression(c: &Context, v: &Value) -> bela_core::Result<Expr> {
    match v {
        // Defined functions (haversine, formula functions) are evaluated
        // through their definitions, in their numerically stable forms.
        Value::Expr(e) if e.context().ptr_eq(c) => c.unfold_all_definitions(e),
        Value::Expr(_) => Err(Error::ContextMismatch),
        Value::Int(n) => Ok(c.integer(n.clone())),
        Value::Float(x) if x.is_finite() => Ok(c.float(*x)),
        _ => Err(Error::Type(
            "find_root requires symbolic expressions or finite real numbers".into(),
        )),
    }
}

fn equation(c: &Context, value: &Value) -> bela_core::Result<Expr> {
    let e = expression(c, value)?;
    if let Node::Compound(Compound::Equality, args) = e.node()
        && let [lhs, rhs] = args.as_ref()
    {
        return c.sub(lhs, rhs);
    }
    Ok(e)
}

fn seq(value: &Value) -> Option<&[Value]> {
    match value {
        Value::List(xs) | Value::Tuple(xs) => Some(xs),
        _ => None,
    }
}

fn constant(c: &Context, value: &Value) -> bela_core::Result<Ball> {
    evaluate_at(&expression(c, value)?, 192)
        .map_err(|e| invalid(format!("expected a finite real numeric bound: {e}")))
}

fn exact(c: &Context, number: &Dyadic) -> bela_core::Result<Value> {
    let n = number.coefficient();
    let e = number.exponent();
    // Limit the size of output rationals. The search endpoints are binary64,
    // but a large residual can have a much larger exponent.
    if e.unsigned_abs() > 16_384 {
        return Err(invalid("root result exceeds the exact output size limit"));
    }
    let e = if e >= 0 {
        c.integer(Integer::from_big(n << e as usize))
    } else {
        c.rational(
            Integer::from_big(n.clone()),
            Integer::from_big(num_bigint::BigInt::from(1u8) << (-e) as usize),
        )?
    };
    Ok(Value::Expr(e))
}

// A conjunction receiver is a system: one equation per conjunct.
fn equations(value: &Value) -> Value {
    if let Value::Expr(e) = value
        && let Node::Compound(Compound::And, args) = e.node()
    {
        return Value::List(args.iter().cloned().map(Value::Expr).collect());
    }
    value.clone()
}

fn run(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let (f, x, interval, start, method) = (
        equations(&args.value(0)),
        args.value(1),
        args.value(2),
        args.value(3),
        args.value(4),
    );
    if start.is_none() == interval.is_none() {
        return Err(invalid("specify exactly one of over= or start=").into());
    }
    let method = c
        .string_value(&method)
        .ok_or_else(|| Error::Type("method must be a string".into()))?;
    // budget=: iterations, as a number of work units or {"work": n}. Time
    // budgets are not supported here yet.
    let budget = args.value(6);
    let work = match c.items(&budget)? {
        Some(Items::Mapping(items)) => match items.as_slice() {
            [(k, v)] if c.string_value(k).as_deref() == Some("work") => v.clone(),
            _ => Value::None,
        },
        _ => budget,
    };
    let steps = match work {
        Value::Int(n) => n
            .to_i64()
            .filter(|n| (1..=256).contains(n))
            .map(|n| n as usize),
        _ => None,
    }
    .ok_or_else(|| {
        invalid("find_root takes a work budget of 1 to 256 iterations (budget=n); time budgets are not supported yet")
    })?;
    let tol = match args.value(5) {
        Value::None => 1e-12,
        v => {
            let min = constant(c.core, &v)?
                .bounds()
                .map_err(|e| invalid(e.to_string()))?
                .0;
            let mut t = min.round_f64();
            if let Some(rounded) = Dyadic::from_f64(t)
                && rounded.compare(&min).map_err(|e| invalid(e.to_string()))? == Ordering::Greater
            {
                t = t.next_down();
            }
            t
        }
    };
    if !(tol.is_finite() && tol > 0.0) {
        return Err(invalid("tolerance must be finite and positive in binary64").into());
    }
    if !interval.is_none() {
        if seq(&f).is_some() || seq(&x).is_some() {
            return Err(invalid("over= takes one variable; a system needs start=").into());
        }
        let interval = over_value(c.core, &interval)?;
        let Some([a, b]) = interval_ends(&interval)? else {
            return Err(invalid("over= must be two real endpoints or an Interval").into());
        };
        let (a, b) = (constant(c.core, &a)?, constant(c.core, &b)?);
        let (f, x) = (equation(c.core, &f)?, expression(c.core, &x)?);
        if !matches!(x.node(), Node::Symbol(_)) {
            return Err(invalid("variable must be a symbol for a search over an interval").into());
        }
        let algorithm = match method.as_str() {
            "auto" | "chandrupatla" => Some(bracket::Method::Chandrupatla),
            "itp" => Some(bracket::Method::Itp),
            "newton" => None,
            other => {
                return Err(invalid(format!(
                    "unknown method {other:?} for over=; valid: 'auto', 'chandrupatla', 'itp', 'newton'"
                ))
                .into());
            }
        };
        let searched = c.detached(|| -> std::result::Result<_, Searched> {
            let Some(algorithm) = algorithm else {
                let lo = a.bounds().map_err(|e| invalid(e.to_string()))?.1;
                let hi = b.bounds().map_err(|e| invalid(e.to_string()))?.0;
                return Ok((newton::solve(c.core, &f, &x, lo, hi, tol, steps)?, "newton"));
            };
            match bracket::solve(c.core, &f, &x, [&a, &b], tol, steps, algorithm)? {
                bracket::Outcome::Root(r) if method == "auto" => Ok((r, "chandrupatla")),
                bracket::Outcome::Root(r) => Ok((r, method.as_str())),
                bracket::Outcome::NoSignChange { lo, hi } if method == "auto" => {
                    Ok((newton::solve(c.core, &f, &x, lo, hi, tol, steps)?, "newton"))
                }
                bracket::Outcome::NoSignChange { .. } => Err(invalid(format!(
                    "method={method:?} needs a sign change between the endpoints of over=, and there is none; method='newton' or 'auto' applies"
                )).into()),
                bracket::Outcome::Partial { message, interval } => {
                    Err(Searched::Partial(message, interval))
                }
            }
        });
        let (r, method) = match searched {
            Ok(found) => found,
            Err(Searched::Failed(e)) => return Err(not_found(e, None)),
            Err(Searched::Partial(message, interval)) => {
                let partial = NumericValue::partial(interval, ROOT_DIGITS)?.value();
                return Err(not_found(
                    Error::NoConvergence(message.into()),
                    Some(partial),
                ));
            }
        };
        let evidence = evidence(
            method,
            Some(r.iterations),
            exact(c.core, &r.residual)?,
            true,
        );
        // A tolerance below binary64 resolution narrows the enclosure past
        // ROOT_DIGITS; the display still shows only certified digits.
        let digits = ROOT_DIGITS.max((-tol.log10()).ceil().clamp(0.0, 4096.0) as u32 + 1);
        return Ok(NumericValue::certified(r.interval, digits, Some(evidence))?.value());
    }
    c.detached(|| open(c.core, &f, &x, &start, &method, tol, steps))
        .map_err(|e| not_found(e, None))
}

/// Why a search over an interval returned no root.
enum Searched {
    Failed(Error),
    /// Stopped early, with the best enclosure found.
    Partial(&'static str, Ball),
}

impl From<Error> for Searched {
    fn from(e: Error) -> Self {
        Searched::Failed(e)
    }
}

// Open searches deliberately report a residual, not an existence proof.
// Keep the Newton/Jacobian path in the existing nsolve engine. Bound the
// accepted scalar syntax up front, before symbolic differentiation.
fn open_input(f: &[Expr], x: &[Expr]) -> bela_core::Result<()> {
    if x.iter().any(|e| !matches!(e.node(), Node::Symbol(_)))
        || x.iter().collect::<HashSet<_>>().len() != x.len()
    {
        return Err(invalid("find_root variables must be distinct symbols"));
    }
    let mut pending = f.iter().collect::<Vec<_>>();
    let mut seen = HashSet::new();
    while let Some(e) = pending.pop() {
        if !seen.insert(e) {
            continue;
        }
        if seen.len() + pending.len() + e.args().len() > 128 {
            return Err(invalid("open find_root exceeds its expression work limit"));
        }
        match e.node() {
            Node::Symbol(_) if x.contains(e) => (),
            Node::Number(_) | Node::Special(Special::Pi | Special::E | Special::EulerGamma) => (),
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) => (),
            Node::Func(
                Func::Sin
                | Func::Cos
                | Func::Tan
                | Func::Exp
                | Func::Log
                | Func::Sinh
                | Func::Cosh
                | Func::Tanh,
                args,
            ) if args.len() == 1 => (),
            _ => {
                return Err(invalid(
                    "unsupported open find_root expression or unbound symbol",
                ));
            }
        }
        pending.extend(e.args());
    }
    Ok(())
}

fn open(
    c: &Context,
    f: &Value,
    x: &Value,
    start: &Value,
    method: &str,
    tol: f64,
    steps: usize,
) -> bela_core::Result<Value> {
    let system = seq(f).is_some() || seq(x).is_some();
    let as_items = |v: &Value| seq(v).map_or(1, |s| s.len());
    if as_items(f) > 8 || as_items(x) > 8 || as_items(start) > 8 {
        return Err(invalid("open find_root supports at most eight coordinates"));
    }
    let f = seq(f)
        .unwrap_or(std::slice::from_ref(f))
        .iter()
        .map(|v| equation(c, v))
        .collect::<bela_core::Result<Vec<_>>>()?;
    let x = seq(x)
        .unwrap_or(std::slice::from_ref(x))
        .iter()
        .map(|v| expression(c, v))
        .collect::<bela_core::Result<Vec<_>>>()?;
    let start = seq(start)
        .unwrap_or(std::slice::from_ref(start))
        .iter()
        .map(|v| {
            constant(c, v)?;
            expression(c, v)
        })
        .collect::<bela_core::Result<Vec<_>>>()?;
    if x.is_empty()
        || f.len() != x.len()
        || (system && start.len() != x.len())
        || (!system && !(1..=2).contains(&start.len()))
    {
        return Err(invalid(
            "find_root requires matching equations, variables and starting coordinates",
        ));
    }
    let default = if system { "newton" } else { "secant" };
    match method {
        "auto" => (),
        m if m == default => (),
        "secant" | "newton" => {
            return Err(invalid(format!(
                "method={method:?} does not apply to {}; method={default:?} or 'auto' applies",
                if system { "a system" } else { "one equation" }
            )));
        }
        other => {
            return Err(invalid(format!(
                "unknown method {other:?} for start=; valid: 'auto', {default:?}"
            )));
        }
    }
    open_input(&f, &x)?;
    let roots = c
        .nsolve(&NsolveArgs {
            f: f.clone(),
            fargs: Some(x.clone()),
            x0: start,
            system,
            prec: 96,
            solver: None,
            tol: Some(c.float(tol)),
            maxsteps: Some(steps),
            verify: true,
        })
        .map_err(|e| match e {
            // The search ran out of steps (or stalled) short of the tolerance:
            // a failed search, not a malformed request.
            Error::InvalidArgument(message) if message.starts_with("Could not find root") => {
                Error::NoConvergence(format!(
                    "the search from start= did not reach the tolerance within budget={steps}: {}",
                    message.lines().next().unwrap_or_default()
                ))
            }
            e => e,
        })?;
    let variables = x.clone();
    let bindings = x
        .into_iter()
        .zip(roots.iter().map(|r| evaluate_at(r, 192)))
        .map(|(x, r)| Ok((x, r?)))
        .collect::<bela_ball_eval::Result<HashMap<_, _>>>()
        .map_err(|e| invalid(format!("open root is not real: {e}")))?;
    let residual_error =
        |e: bela_ball_eval::Failure| invalid(format!("cannot check open root residual: {e}"));
    let mut residual = Dyadic::integer(0).expect("zero");
    for e in f {
        let upper = evaluate_bound_at(&e, &bindings, 192)
            .and_then(|b| Ok(b.abs()?.bounds()?.1))
            .map_err(residual_error)?;
        if upper
            .compare(&residual)
            .map_err(|e| invalid(e.to_string()))?
            == Ordering::Greater
        {
            residual = upper;
        }
    }
    if residual
        .compare(&Dyadic::from_f64(tol).expect("finite"))
        .map_err(|e| invalid(e.to_string()))?
        == Ordering::Greater
    {
        return Err(Error::NoConvergence(
            "open root did not meet the residual tolerance".into(),
        ));
    }
    let evidence = evidence(default, None, exact(c, &residual)?, false);
    let mut roots = roots.into_iter().map(|root| {
        let text = root.to_string();
        NumericValue::approximate(root, text, evidence.clone()).value()
    });
    // A system answers like `solve`: a dict keyed by unknown, in their order.
    Ok(if system {
        Value::Dict(variables.into_iter().map(Value::Expr).zip(roots).collect())
    } else {
        roots.next().expect("one root")
    })
}
