//! SV1 predicate evaluation and relational decomposition without an adapter.
use bela_core::predicate::{Pred, PredRef, as_predicate};
use bela_core::{Context, Error, Expr, Result};

pub fn apply(c: &Context, predicate: &Expr, args: &[Expr]) -> Result<Expr> {
    if let Some(PredRef::Builtin(kind)) = as_predicate(predicate) {
        if kind == Pred::IsTrue && args.len() == 1 {
            return Ok(c.is_true_pred(&args[0]));
        }
        if kind.is_binary() && args.len() != 2 {
            return Err(Error::InvalidArgument(format!(
                "Binary relation takes two arguments, but got {}.",
                args.len()
            )));
        }
    }
    Ok(c.applied(predicate, args))
}

pub fn eval(
    c: &Context,
    predicate: &Expr,
    assumptions: &Expr,
    global: &[Expr],
    args: Option<&[Expr]>,
) -> Result<Option<bool>> {
    let asker = crate::ask::Asker {
        ctx: c,
        assumptions: assumptions.clone(),
        global,
        refined: Default::default(),
    };
    match args {
        Some(args) => asker.eval(predicate, args),
        None => asker.eval_ask(predicate),
    }
}
