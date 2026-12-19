//! Small predicate selectors shared by Python views and native operations.
use crate::prelude::*;
use bela_core::predicate::Pred;
use bela_core::{Context, Error, Expr, Result};

pub fn predicate(name: &str) -> Result<Pred> {
    Pred::from_name(name).ok_or_else(|| Error::InvalidArgument(format!("no predicate Q.{name}")))
}

pub type RelationInfo = (
    Option<bool>,
    Option<bool>,
    Option<&'static str>,
    Option<&'static str>,
);
pub fn relation_info(name: &str) -> Result<RelationInfo> {
    let p = predicate(name)?;
    Ok((
        p.is_reflexive(),
        p.is_symmetric(),
        p.reversed().map(Pred::name),
        p.negated().map(Pred::name),
    ))
}

pub fn compare(
    c: &Context,
    ge: bool,
    lhs: &Expr,
    rhs: &Expr,
    assumptions: Option<&Expr>,
    global: &[Expr],
) -> Result<Option<bool>> {
    if ge {
        c.is_ge_assuming(lhs, rhs, assumptions, global)
    } else {
        c.is_eq_assuming(lhs, rhs, assumptions, global)
    }
}

pub fn fact_named(name: &str) -> Option<bela_core::assume::Fact> {
    bela_core::assume::Fact::ALL
        .iter()
        .copied()
        .find(|f| f.name() == name)
}

#[cfg(test)]
#[path = "slim_t1/tests.rs"]
mod tests;
