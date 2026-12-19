//! Sequence construction and scalar methods over engine-owned expressions.
use bela_series::prelude::SequencesRecurrenceContext as _;
use bela_series::prelude::SequencesContext as _;
#[allow(unused_imports)]
use bela_series::prelude::*;
use crate::context::expression_args::{e, es, list};
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, Value};
use bela_series::LimitsArg;
use bela_core::{Compound, Error, Expr, Node};

fn sequence(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let raw = a.value(0);
    if matches!(raw, Value::List(_)) && a.value(1).is_none() {
        return Err(
            Error::Attribute("'list' object has no attribute 'free_symbols'".into()).into(),
        );
    }
    let seq = if matches!(raw, Value::List(_) | Value::Tuple(_)) {
        ctx.core.tuple(&es(ctx, &raw)?)?
    } else {
        ctx.sympify_expr(&raw)?
    };
    let raw = a.value(1);
    let limits = if raw.is_none() {
        None
    } else if matches!(raw, Value::List(_) | Value::Tuple(_))
        || matches!(&raw, Value::Expr(x) if matches!(x.node(), Node::Compound(Compound::Tuple, _)))
    {
        Some(LimitsArg::Seq(es(ctx, &raw)?))
    } else {
        Some(LimitsArg::Other(ctx.sympify_expr(&raw)?))
    };
    let out = if matches!(seq.node(), Node::Compound(Compound::Tuple, _)) {
        ctx.core.seq_per_new(&seq, limits.as_ref())?
    } else {
        ctx.core.seq_formula_new(&seq, limits.as_ref())?
    };
    Ok(Value::Expr(out))
}
fn coeff_entry(core: &bela_core::Context, seq: &Expr, pt: &Expr) -> Result<Value> {
    Ok(Value::Expr(core.seq_coeff(seq, pt)?))
}
fn coeff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (seq, pt) = (e(ctx, a, 0)?, e(ctx, a, 1)?);
    ctx.detached(|| coeff_entry(ctx.core, &seq, &pt))
}
fn find_linear_recurrence(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let seq = e(ctx, a, 0)?;
    let n = a.int(ctx, 1)?;
    let d = if a.value(2).is_none() {
        None
    } else {
        Some(
            usize::try_from(a.int(ctx, 2)?)
                .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?,
        )
    };
    let gfvar = if a.value(3).is_none() {
        None
    } else {
        Some(e(ctx, a, 3)?)
    };
    let (coeffs, gf) = ctx.detached(|| {
        ctx.core
            .seq_find_linear_recurrence(&seq, n, d, gfvar.as_ref())
    })?;
    Ok(if gfvar.is_none() {
        list(coeffs)
    } else {
        Value::Tuple(vec![list(coeffs), gf.map_or(Value::None, Value::Expr)])
    })
}
pub static SEQUENCE: Op = Op::function(
    "sequence",
    "sympy.series.sequences.sequence",
    &[pos("seq", Ty::Any), opt("limits", Ty::Any, Lit::None)],
    Ty::Any,
    sequence,
);
pub static COEFF: Op = Op::method(
    "SeqBase.coeff",
    "sympy.series.sequences.SeqBase.coeff",
    "SeqBase",
    &[pos("self", Ty::Any), pos("pt", Ty::Any)],
    Ty::Any,
    coeff,
)
.fast(crate::Fast::ExprPair(coeff_entry));
pub static FIND_LINEAR_RECURRENCE: Op = Op::method(
    "SeqBase.find_linear_recurrence",
    "sympy.series.sequences.SeqBase.find_linear_recurrence",
    "SeqBase",
    &[
        pos("self", Ty::Any),
        pos("n", Ty::Int),
        opt("d", Ty::Any, Lit::None),
        opt("gfvar", Ty::Any, Lit::None),
    ],
    Ty::Any,
    find_linear_recurrence,
);
