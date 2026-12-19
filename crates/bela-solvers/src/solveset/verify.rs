//! Cutting a set of candidates down to the solutions of the original
//! equation, for methods that can add solutions: clearing radicals, and
//! combining logarithms.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::Context;
use crate::assume::facts;
use crate::checksol::CheckOpts;
use crate::error::Result;
use crate::expr::{Compound, Expr};
use crate::set_node::{is_finiteset, set_kind};

/// Whether `e` is zero for all values of its parameters (`Some(true)`), for
/// none of them (`Some(false)`), or possibly for some.
pub(crate) fn vanishes(c: &Context, e: &Expr) -> Result<Option<bool>> {
    if let Some(zero) = facts(e).zero() {
        return Ok(Some(zero));
    }
    let u = c.dummy(Some("u"), &[], None)?;
    let opts = CheckOpts {
        minimal: true,
        ..CheckOpts::default()
    };
    if let Some(zero) = c.checksol(&u, &[(u.clone(), e.clone())], opts)? {
        return Ok(Some(zero));
    }
    Ok(facts(&c.simplified(e)?).zero())
}

/// The members of `candidates` that solve `f = 0`. A member that can't be
/// decided, or an infinite set, keeps the equation as its condition.
pub(crate) fn solutions_among(
    c: &Context,
    f: &Expr,
    symbol: &Expr,
    candidates: &Expr,
    domain: &Expr,
) -> Result<Expr> {
    let conditional = |base: &Expr| -> Result<Expr> {
        let equation = c.relational(Compound::Equality, f, &c.zero())?;
        c.condition_set(symbol, &equation, base)
    };
    match set_kind(candidates) {
        Some(Compound::EmptySet) => Ok(candidates.clone()),
        Some(Compound::ConditionSet) => conditional(domain),
        Some(Compound::Complement) => {
            let kept = solutions_among(c, f, symbol, &candidates.args()[0], domain)?;
            c.set_complement(&kept, &candidates.args()[1], true)
        }
        Some(Compound::Union) => {
            let parts = candidates
                .args()
                .iter()
                .map(|part| solutions_among(c, f, symbol, part, domain))
                .collect::<Result<Vec<_>>>()?;
            c.set_union(parts, true)
        }
        _ if is_finiteset(candidates) => {
            let (mut solutions, mut open) = (vec![], vec![]);
            for candidate in c.elements(candidates).to_vec() {
                match vanishes(c, &c.subs(f, symbol, &candidate)?)? {
                    Some(true) => solutions.push(candidate),
                    Some(false) => {}
                    None => open.push(candidate),
                }
            }
            let solutions = c.finite_set(solutions, true)?;
            if open.is_empty() {
                return Ok(solutions);
            }
            c.union2(&solutions, &conditional(&c.finite_set(open, true)?)?)
        }
        _ => conditional(candidates),
    }
}
