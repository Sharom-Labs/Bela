//! Sum-factoring leaf from the mixed scalar/asymptotic group.
use super::solver_helpers::items;
use crate::{Args, Ctx, Op, Result, Value};
use crate::bind::bind;
use crate::op::{Lit, Ty, opt, pos};
use bela_core::Compound;
fn factor_sum(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = if ctx.truthy(&a.value(1))? {
        super::concrete::limits_new(ctx, Compound::Sum, a.value(0), &items(ctx, &a.value(1))?)?
    } else {
        a.value(0)
    };
    let op = &super::exprtools::FACTOR_TERMS;
    let args = bind(
        op,
        vec![value, a.value(2), a.value(3), a.value(4), a.value(5)],
        Vec::<(&str, Value)>::new(),
    )?;
    op.run(ctx, &args)
}
pub static FACTOR_SUM: Op = Op::function(
    "factor_sum",
    "sympy.simplify.simplify.factor_sum",
    &[
        pos("self", Ty::Any),
        opt("limits", Ty::Any, Lit::None),
        opt("radical", Ty::Truthy, Lit::Bool(false)),
        opt("clear", Ty::Truthy, Lit::Bool(false)),
        opt("fraction", Ty::Truthy, Lit::Bool(false)),
        opt("sign", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    factor_sum,
);
