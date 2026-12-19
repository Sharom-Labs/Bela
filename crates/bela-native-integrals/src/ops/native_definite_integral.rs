//! Native scalar integration with explicit domain and branch restrictions.
//! Finite polynomial integration uses the fundamental theorem; the real
//! logarithmic reciprocal uses a domain-split Rubi substitution.
use bela_core::{Compound, Error, Expr, Node};

use crate::op::{Lit, Ty, kwonly, posonly, varargs};
use crate::{Args, Ctx, Op, Result, Value};

pub static INTEGRAL: Op = Op::function(
    "native.integral",
    "sympy_bela.Expression.integral",
    &[
        posonly("expression", Ty::Basic),
        varargs("variables", Ty::Basic),
        kwonly("over", Ty::Any, Lit::None),
    ],
    Ty::Basic,
    integral,
);

fn bounds(c: &Ctx<'_>, value: Value) -> Result<(Expr, Expr)> {
    match value {
        Value::List(items) | Value::Tuple(items) => {
            if let [a, b] = items.as_slice() {
                return Ok((c.convert(a)?, c.convert(b)?));
            }
        }
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => {
            if let [a, b] = e.args() {
                return Ok((a.clone(), b.clone()));
            }
        }
        Value::None => return Err(Error::NotImplemented(
            "no supported native antiderivative for this input; specify over=(a, b) for a definite integral".into(),
        ).into()),
        _ => return Err(Error::NotImplemented(
            "native integration over a region is not supported; use over=(a, b) for an interval".into(),
        ).into()),
    }
    Err(Error::InvalidArgument("over= needs two endpoints".into()).into())
}

fn integral(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cx = c.core;
    let f = a.expr(c, 0)?;
    let variables = a.varargs_exprs(c)?;
    for v in &variables {
        if !matches!(v.node(), Node::Symbol(_)) {
            let message = if v.as_number().is_some() {
                "positional arguments must be integration variables; pass bounds as over=(a, b)"
            } else {
                "an integration variable must be a symbol"
            };
            return Err(Error::Type(message.into()).into());
        }
    }
    let [x] = variables.as_slice() else {
        return Err(Error::Type("specify one variable per definite integral; chain calls to integrate over several variables".into()).into());
    };
    if a.value(2).is_none()
        && let Some(primitive) = real_log_reciprocal(cx, &f, x)?
    {
        return Ok(Value::Expr(primitive));
    }
    let (lo, hi) = bounds(c, a.value(2))?;
    Ok(Value::Expr(bela_integrals::finite_polynomial::integrate(
        cx, &f, x, &lo, &hi,
    )?))
}

// Rubi 3.1.2 #2 specialized to u = log x: du = dx/x, leaving
// ∫ du/u. The real logarithm in the result must be defined, so split
// u at zero. This returns one antiderivative on each component, not
// a claim of a single integration constant tying disconnected domains.
fn real_log_reciprocal(cx: &bela_core::Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    use bela_core::{Func, Special, assume::facts};
    if facts(x).real() != Some(true) {
        return Ok(None);
    }
    let u = cx.func_r(Func::Log, vec![x.clone()])?;
    if f != &cx.div(&cx.one(), &cx.mul([x.clone(), u.clone()])?)?
        && f != &cx.mul([cx.div(&cx.one(), x)?, cx.div(&cx.one(), &u)?])?
    {
        return Ok(None);
    }
    let gt = |a: &Expr, b: &Expr| cx.relational(Compound::StrictGreaterThan, a, b);
    let below = cx.and_or(true, vec![gt(x, &cx.zero())?, gt(&cx.one(), x)?])?;
    let above = gt(x, &cx.one())?;
    let lower_primitive = cx.func_r(Func::Log, vec![cx.neg(&u)?])?;
    let upper_primitive = cx.func_r(Func::Log, vec![u])?;
    Ok(Some(cx.piecewise(
        vec![
            (lower_primitive, below),
            (upper_primitive, above),
            (cx.special(Special::NaN), cx.boolean(true)),
        ],
        true,
    )))
}

crate::register_ops! { INTEGRAL }
