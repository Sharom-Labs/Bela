//! Opt-in exact limit diagnostics. The compatibility operation keeps its
//! held `Limit` and byte-exact errors; numerical estimates are never used
//! as answers to this operation.
use bela_core::{Compound, Error, Expr, Node, Special, assume::facts, traverse::has_where};
use bela_series::prelude::LimitseqContext;

use crate::op::{Lit, Param, Ty, kwonly, kwonly_required, pos, posonly};
use crate::{Args, Ctx, Op, Result, Value};

const PARAMETERS: [Param; 4] = [
    posonly("expression", Ty::Expr),
    pos("variable", Ty::Expr),
    kwonly_required("to", Ty::Expr),
    kwonly("side", Ty::Str, Lit::Str("both")),
];
const SUGGESTION: &str = "for a convergent series with numeric partial sums, try SeriesExpansion.limit_estimate(method=...) for an estimate, not an exact limit";

pub static LIMIT: Op = Op::function(
    "native.limit",
    "sympy_bela.Expression.limit",
    &PARAMETERS,
    Ty::Expr,
    |c, a| match evaluate(c, a)? {
        Some(e) => Ok(Value::Expr(e)),
        None => {
            Err(Error::Unsupported(format!("the exact limit was undecided; {SUGGESTION}")).into())
        }
    },
);

pub static SUGGESTIONS: Op = Op::function(
    "native.limit.suggestions",
    "sympy_bela.Expression.limit.suggestions",
    &PARAMETERS,
    Ty::Any,
    |c, a| {
        Ok(Value::Tuple(if evaluate(c, a)?.is_none() {
            vec![Value::str(SUGGESTION)]
        } else {
            vec![]
        }))
    },
);

fn evaluate(c: &Ctx<'_>, a: &Args) -> Result<Option<Expr>> {
    let (e, x, to) = (a.expr(c, 0)?, a.expr(c, 1)?, a.expr(c, 2)?);
    let side = match c.string_value(&a.value(3)).as_deref() {
        Some("both") => "+-",
        Some("left") => "-",
        Some("right") => "+",
        _ => return Err(Error::InvalidArgument("side= must be both, left or right".into()).into()),
    };
    if matches!(x.node(), Node::Compound(Compound::Tuple, _)) {
        return Ok(None); // A true joint limit is not a sequence of scalar limits.
    }
    if !matches!(x.node(), Node::Symbol(_)) {
        return Err(Error::Type("a limit variable must be a symbol".into()).into());
    }
    let cx = c.core;
    let side = if to == cx.oo() {
        "-"
    } else if to == cx.neg_oo() {
        "+"
    } else {
        side
    };
    let found = c.detached(|| {
        if to == cx.oo() && facts(&x).integer() == Some(true) {
            // An integer variable specifies a sequence, not the surrounding
            // real interpolation. In particular no real-axis answer stands in.
            return cx.limit_seq(&e, Some(&x), 5);
        }
        if facts(&x).integer() == Some(true) {
            return Ok(None);
        }
        let held = cx.limit_node(&e, &x, &to, side)?;
        cx.limit_doit(&held, false).map(Some)
    });
    match found {
        Ok(Some(e))
            if !has_where(&e, |x| {
                matches!(
                    x.node(),
                    Node::Compound(Compound::Limit | Compound::AccumBounds, _)
                        | Node::Special(Special::NaN | Special::ComplexInfinity)
                )
            }) =>
        {
            Ok(Some(e))
        }
        Ok(_) | Err(Error::NotImplemented(_) | Error::Unsupported(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

crate::register_ops! { LIMIT, SUGGESTIONS }
