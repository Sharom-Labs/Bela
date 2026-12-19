//! Native scalar differentiation. The caller's variable order is semantic;
//! the compatibility constructor's sorting mode must not be used here.
use bela_core::assume::facts;
use bela_core::build::logic::is_expr;
use bela_core::traverse::has_where;
use bela_core::{Compound, Context, Error, Expr, Func, Integer, Node, Number, Special};
use bela_native_base::derivative_at_point::derivative_at_point;

use crate::op::{Lit, Ty, kwonly, posonly, varargs};
use crate::{Args, Ctx, Op, Result, Value};

pub static DERIVATIVE: Op = Op::function(
    "native.derivative",
    "sympy_bela.Expression.derivative",
    &[
        posonly("expression", Ty::Basic),
        varargs("variables", Ty::Basic),
        kwonly("order", Ty::Any, Lit::Int(1)),
        kwonly("at", Ty::Basic, Lit::None),
    ],
    Ty::Basic,
    derivative,
);

fn has_derivative(e: &Expr) -> bool {
    has_where(e, |node| {
        matches!(node.node(), Node::Compound(Compound::Derivative, _))
    })
}

fn order_items(value: &Value) -> Option<Vec<Value>> {
    match value {
        Value::List(xs) | Value::Tuple(xs) => Some(xs.clone()),
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => {
            Some(e.args().iter().cloned().map(Value::Expr).collect())
        }
        _ => None,
    }
}

fn orders(c: &Ctx<'_>, given: Option<&Value>, count: usize) -> Result<Vec<Expr>> {
    let Some(given) = given else {
        return Ok(vec![c.core.one(); count]);
    };
    let values = if count == 1 {
        // A sequence with one variable is checked for length like the
        // several-variable form (and like `f.derivative(order=...)`)
        // rather than failing to convert the tuple.
        match order_items(given) {
            Some(xs) if xs.len() == 1 => xs,
            Some(xs) => {
                return Err(Error::InvalidArgument(format!(
                    "order= has {} entries but there is 1 differentiation variable; give \
                     one order per variable, or a single integer for one variable",
                    xs.len()
                ))
                .into());
            }
            None => vec![given.clone()],
        }
    } else {
        order_items(given)
            .filter(|xs| xs.len() == count)
            .ok_or_else(|| {
                Error::InvalidArgument("order= needs one entry per differentiation variable".into())
            })?
    };
    values
        .iter()
        .map(|value| {
            let n = c.convert(value)?;
            let assumptions = facts(&n);
            if !is_expr(&n)
                || matches!(n.node(), Node::Str(_))
                || bela_matrices::is_matrix(&n)
                || matches!(n.as_number(), Some(Number::Rational(_) | Number::Float(_)))
                || assumptions.integer() == Some(false)
                || assumptions.negative() == Some(true)
            {
                return Err(Error::InvalidArgument(
                    "order= must be a nonnegative integer or a symbolic order".into(),
                )
                .into());
            }
            Ok(n)
        })
        .collect()
}

fn derivative(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cx = c.core;
    let mut result = a.expr(c, 0)?;
    let original = result.clone();
    if !is_expr(&result)
        || matches!(result.node(), Node::Str(_))
        || bela_matrices::is_matrix(&result)
    {
        return Err(Error::Type("derivative() requires a scalar expression".into()).into());
    }
    let variables = a.varargs_exprs(c)?;
    if variables.is_empty() {
        return Err(Error::Type("derivative() needs a differentiation variable".into()).into());
    }
    for v in &variables {
        if !matches!(v.node(), Node::Symbol(_)) {
            return Err(Error::Type(if v.as_number().is_some() {
                format!("a positional argument must be a variable; did you mean order={v}?")
            } else {
                "a differentiation variable must be a symbol".into()
            })
            .into());
        }
    }
    let point = a.opt_expr(c, 3)?;
    if point.is_some() && variables.len() != 1 {
        return Err(Error::InvalidArgument("at= requires a single variable".into()).into());
    }
    let counts = orders(c, a.given(2), variables.len())?;
    let given_order = (counts.len() == 1).then(|| counts[0].clone());
    let mut requested: Vec<_> = variables.iter().cloned().zip(counts).collect();

    // Peel off only evaluated steps in caller order. Once expansion is
    // unavailable, keep the remaining operator word (including a symbolic
    // order that may be zero) rather than sorting or guessing at a result.
    // The cap bounds construction for requests like a huge power of D on
    // a function whose derivatives grow indefinitely.
    let mut work = 64;
    'variables: for i in 0..requested.len() {
        loop {
            let (symbol, count) = &requested[i];
            if count.is_zero() {
                break;
            }
            if count.as_number().is_none()
                && i + 1 == requested.len()
                && !has_derivative(&result)
                && let Some(closed) = closed_nth_derivative(cx, &result, symbol, count)?
            {
                result = closed;
                break 'variables;
            }
            if work == 0
                || !matches!(count.as_number(), Some(Number::Integer(_)))
                || has_derivative(&result)
                || bela_series::differential_operator::has_operand(&result)
            {
                result = cx.derivative(&result, &requested[i..], false)?;
                break 'variables;
            }
            let Some(next) = cx.derivative_once(&result, symbol)? else {
                result = cx.derivative(&result, &requested[i..], false)?;
                break 'variables;
            };
            if next == result {
                // A fixed point under this operator accounts for every
                // remaining positive integer repetition of this variable.
                break;
            }
            result = next;
            let Some(Number::Integer(count)) = count.as_number() else {
                unreachable!()
            };
            requested[i].1 = cx.integer(count.sub(&Integer::ONE));
            work -= 1;
        }
    }
    if let Some(point) = point {
        let variable = &variables[0];
        result = if has_derivative(&result) {
            cx.subs_node(&result, std::slice::from_ref(variable), &[point.clone()])?
        } else {
            cx.subs_(&result, variable, &point)?
        };
        // A formula singular at a point where the function is not (the
        // derivative of sinc at 0) has no value there; the derivative is
        // the limit of the derivative when the function is continuous.
        let order = match given_order.as_ref().and_then(|n| n.as_number()) {
            Some(Number::Integer(k)) => k.to_i64().and_then(|k| usize::try_from(k).ok()),
            _ => None,
        };
        if let Some(order) = order.filter(|&k| k <= 16) {
            result = derivative_at_point(cx, &original, variable, order, &point, result)?;
        }
    }
    Ok(Value::Expr(result))
}

/// The `n`-th derivative in `x` for a symbolic order `n` (a nonnegative
/// integer), in closed form where one is known and valid for every n:
/// `exp(a*x + b)` → `a**n*exp(a*x + b)`, `sin(a*x + b)` →
/// `a**n*sin(a*x + b + n*pi/2)`, `cos` likewise, polynomial terms
/// `x**k` (k a known nonnegative integer) → `k!/(k - n)!*x**(k - n)` for
/// n <= k and 0 beyond, constant factors and sums term by term. `None`
/// when a term has no such form.
fn closed_nth_derivative(cx: &Context, e: &Expr, x: &Expr, n: &Expr) -> Result<Option<Expr>> {
    if !cx.has_free(e, x) {
        // A constant: its 0-th derivative is itself, later ones vanish.
        return Ok(None);
    }
    match e.node() {
        Node::Add(terms) => {
            let mut parts = Vec::with_capacity(terms.len());
            for term in terms.iter() {
                if !cx.has_free(term, x) {
                    // A constant term survives only the 0-th derivative.
                    parts.push(cx.piecewise(
                        vec![
                            (
                                term.clone(),
                                cx.relational(Compound::Equality, n, &cx.zero())?,
                            ),
                            (cx.zero(), cx.special(Special::True)),
                        ],
                        true,
                    ));
                    continue;
                }
                let Some(part) = closed_nth_derivative(cx, term, x, n)? else {
                    return Ok(None);
                };
                parts.push(part);
            }
            Ok(Some(cx.add(parts)?))
        }
        Node::Mul(factors) => {
            let (dependent, constant): (Vec<Expr>, Vec<Expr>) =
                factors.iter().cloned().partition(|f| cx.has_free(f, x));
            let [single] = &dependent[..] else {
                return Ok(None);
            };
            let Some(part) = closed_nth_derivative(cx, single, x, n)? else {
                return Ok(None);
            };
            Ok(Some(cx.mul(constant.into_iter().chain([part]))?))
        }
        Node::Func(f @ (Func::Exp | Func::Sin | Func::Cos), args) if args.len() == 1 => {
            let argument = &args[0];
            let slope = cx.diff1(argument, x)?;
            if cx.has_free(&slope, x) || slope.is_zero() {
                return Ok(None);
            }
            let scale = cx.pow(&slope, n)?;
            let value = match f {
                Func::Exp => e.clone(),
                _ => {
                    let quarter_turns = cx.mul([n.clone(), cx.special(Special::Pi), cx.half()])?;
                    let shifted = cx.add([argument.clone(), quarter_turns])?;
                    cx.func(*f, &[shifted])?
                }
            };
            Ok(Some(cx.mul([scale, value])?))
        }
        _ if e == x => closed_power(cx, x, &Integer::ONE, n),
        Node::Pow(args)
            if args[0] == *x
                && matches!(args[1].as_number(), Some(Number::Integer(k)) if !k.is_negative()) =>
        {
            let Some(Number::Integer(k)) = args[1].as_number() else {
                unreachable!()
            };
            closed_power(cx, x, k, n)
        }
        _ => Ok(None),
    }
}

/// The n-th derivative of `x**k` for a known integer k >= 0: the falling
/// factorial k!/(k - n)! times `x**(k - n)` while n <= k, and 0 after.
fn closed_power(cx: &Context, x: &Expr, k: &Integer, n: &Expr) -> Result<Option<Expr>> {
    let k = cx.integer(k.clone());
    let falling = cx.func(Func::FallingFactorial, &[k.clone(), n.clone()])?;
    let power = cx.pow(x, &cx.sub(&k, n)?)?;
    let term = cx.mul([falling, power])?;
    Ok(Some(cx.piecewise(
        vec![
            (term, cx.relational(Compound::LessThan, n, &k)?),
            (cx.zero(), cx.special(Special::True)),
        ],
        true,
    )))
}

crate::register_ops! { DERIVATIVE }
