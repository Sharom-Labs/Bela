//! Which integrals in an answer are `NonElementaryIntegral`s: those with a proof
//! in [`super::proof`], and no others.
#[allow(unused_imports)]
use crate::prelude::*;

use super::proof;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node};
use crate::{Conds, IntegralHints};

/// The work for the integrals that a usual answer leaves, all together.
const USUAL: u64 = 1_000_000;

/// What the algorithm left of the integral of `f`, as an `Integral` where
/// [`proof`] doesn't confirm that `i` isn't elementary. The algorithm
/// takes constants as independent of each other, but the coefficient in
/// `(2**m - exp(m*log(2)))*exp(x**2)` is zero, and a term of a sum that it
/// takes apart can be elementary on its own.
pub(crate) fn confirmed(c: &Context, f: &Expr, x: &Expr, i: Expr) -> Result<Expr> {
    let Node::Compound(Compound::NonElementaryIntegral, args) = i.node() else {
        return Ok(i);
    };
    let indefinite = args.len() == 2 && args[1].args().len() == 1;
    if indefinite
        && (proof::not_elementary(c, &args[0], x).is_ok()
            || (args[0] != *f && proof::not_elementary(c, f, x).is_ok()))
    {
        return Ok(i);
    }
    c.limits_new_(Compound::Integral, &args[0], args[1..].to_vec(), 1)
}

/// [`confirmed`] for each integral in the answer `value`.
fn confirmed_in(c: &Context, value: Expr) -> Result<Expr> {
    let mut map = crate::hash::ExprMap::default();
    for i in crate::traverse::post_order(std::slice::from_ref(&value)) {
        if let Node::Compound(Compound::NonElementaryIntegral, args) = i.node()
            && let Some(x) = args.get(1).and_then(|limits| limits.args().first())
        {
            let found = confirmed(c, &args[0], x, i.clone())?;
            // They are equal, with and without the claim.
            if found.id() != i.id() {
                map.insert(i, found);
            }
        }
    }
    Ok(if map.is_empty() {
        value
    } else {
        c.xreplace_one(&value, &map)
    })
}

/// The answer `value` of `Integral.doit` with `hints`, with a claim at each
/// integral that is proved not to be elementary. Only where every method was
/// tried does an integral that is left have no answer in special functions
/// either. `highest` allows all the work of [`proof`]. There is no attempt in a
/// computation whose work is limited: that one needs its work itself.
pub(crate) fn stated(
    c: &Context,
    value: Expr,
    hints: &IntegralHints,
    highest: bool,
) -> Result<Expr> {
    let value = confirmed_in(c, value)?;
    let every_method = hints.conds == Conds::Piecewise
        && [hints.manual, hints.meijerg, hints.risch, hints.heurisch]
            .iter()
            .all(Option::is_none);
    if !every_method || bela_par::work::is_limited() {
        return Ok(value);
    }
    let value = crate::integral::rest::with_rest_done(c, value, highest)?;
    let mut left = 0;
    c.with_claims(&value, &mut |_, _| {
        left += 1;
        false
    });
    let limit = if highest {
        proof::WORK
    } else {
        USUAL / left.max(1)
    };
    Ok(c.with_claims(&value, &mut |f, x| {
        proof::not_elementary_within(c, f, x, limit).is_ok()
    }))
}
