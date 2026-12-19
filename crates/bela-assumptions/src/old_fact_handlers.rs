//! Compatibility bridge: F1 owns the gamma/factorial fact algorithms.
use crate::assume::Fact;
use crate::{Context, Expr, Func};

/// Keep the old specialist callback contract without a second algorithm copy.
pub(crate) fn gamma_family(
    c: &Context,
    func: Func,
    args: &[Expr],
    fact: Fact,
) -> Option<Option<bool>> {
    crate::ext::special_functions::get()?.fact(c, func, args, fact)
}
