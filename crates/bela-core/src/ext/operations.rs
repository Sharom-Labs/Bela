//! Class operations that do not require another static head flag.
use super::{ExtFamily, family, head};
use crate::{Context, Expr, Result};

pub fn of(e: &Expr) -> Option<&'static dyn ExtFamily> {
    head(e).map(|h| family(family(h.family).arithmetic_family(h)))
}
/// Class recognition, without decoding an owner's enum.
pub fn is_random_symbol(e: &Expr) -> bool {
    head(e).is_some_and(|h| family(h.family).is_random_symbol(h))
}
pub fn is_add(e: &Expr) -> bool {
    head(e).is_some_and(|h| family(h.family).is_add(h))
}
pub fn is_mul(e: &Expr) -> bool {
    head(e).is_some_and(|h| family(h.family).is_mul(h))
}
pub fn zero_like(cx: &Context, e: &Expr) -> Result<Expr> {
    match of(e).and_then(|f| f.zero_like(cx, e)) {
        Some(result) => result,
        None => Ok(cx.zero()),
    }
}
pub fn elementwise(
    cx: &Context,
    e: &Expr,
    f: &mut dyn FnMut(&Expr) -> Result<Expr>,
) -> Option<Result<Expr>> {
    of(e).and_then(|family| family.elementwise(cx, e, f))
}
pub fn is_eq(lhs: &Expr, rhs: &Expr) -> Option<bool> {
    of(lhs)
        .and_then(|f| f.is_eq(lhs, rhs))
        .or_else(|| of(rhs).and_then(|f| f.is_eq(lhs, rhs)))
}
