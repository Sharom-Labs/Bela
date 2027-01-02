//! The integrals left in an answer with several terms, each once more by itself.
//!
//! Where one term of a sum has no antiderivative, the methods give up the whole
//! sum: an answer in pieces is of no use to what they try next. What stays is
//! an integral of the sum, which is taken apart only then, to take constants
//! out, and its terms haven't been tried.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::RefCell;
use std::collections::HashMap;

use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node};
use crate::hash::ExprMap;

/// The work for all integrals left in a usual answer together.
const WORK: u64 = 5_000_000;

/// So many of them, the shortest, have the rules as well. The search for a rule
/// takes most of the time where there is none, and isn't limited by [`WORK`].
const WITH_RULES: usize = 6;

/// Entries kept before all are dropped.
const ENTRIES: usize = 1000;

thread_local! {
    /// The answer for an integral, if it has one, with the work allowed for it and
    /// whether the rules were used.
    static KNOWN: RefCell<HashMap<(Expr, bool), (u64, Option<Expr>)>> = RefCell::new(HashMap::new());
}

pub(crate) fn clear() {
    let old = KNOWN.take();
    drop(old);
}

/// The indefinite integrals among the terms of a sum in `e`, and their factors.
fn parts(e: &Expr, in_sum: bool, found: &mut Vec<Expr>) {
    match e.node() {
        Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, args)
            if in_sum && args.len() == 2 && args[1].args().len() == 1 && !found.contains(e) =>
        {
            found.push(e.clone());
        }
        Node::Add(terms) => terms.iter().for_each(|t| parts(t, true, found)),
        Node::Mul(factors) => factors.iter().for_each(|t| parts(t, in_sum, found)),
        _ => {}
    }
}

/// The integral `i` without an integral left in it, and the work done.
fn solved(c: &Context, i: &Expr, limit: u64, rules: bool) -> Result<(Option<Expr>, u64)> {
    let key = (i.clone(), rules);
    let hit = KNOWN.with_borrow(|known| known.get(&key).cloned());
    if let Some((tried, found)) = hit
        && (found.is_some() || tried >= limit)
    {
        return Ok((found, 0));
    }
    let (f, x) = (&i.args()[0], &i.args()[1].args()[0]);
    let found = bela_par::work::limited(limit, || {
        let integral = || crate::integrate_part(c, f, std::slice::from_ref(x));
        if rules {
            integral()
        } else {
            crate::rule_based::suspended(integral)
        }
    });
    let (found, used) = match found {
        Some((found, used)) => (Some(found), used),
        None => (None, limit),
    };
    let found = match found {
        Some(Ok(e)) if !crate::has_integral(&e) && !crate::undefined(&e) => Some(e),
        Some(Err(e)) if super::effort::is_stop(&e) => return Err(e),
        Some(Err(e)) if crate::recursion::is_recursion_error(&e) => return Err(e),
        _ => {
            let _ = crate::build::take_pending_error();
            None
        }
    };
    KNOWN.with_borrow_mut(|known| {
        if known.len() >= ENTRIES {
            known.clear();
        }
        known.insert(key, (limit, found.clone()));
    });
    Ok((found, used))
}

/// `value`, the answer of all methods, with the answers of its integrals. One
/// that is the whole answer has just been tried. `highest` allows more work.
pub(crate) fn with_rest_done(c: &Context, value: Expr, highest: bool) -> Result<Expr> {
    let mut left = vec![];
    parts(&value, false, &mut left);
    if left.is_empty() {
        return Ok(value);
    }
    let mut work = if highest {
        bela_par::work::MOST_ALLOWED
    } else {
        WORK
    };
    // The short ones first, which need the least.
    left.sort_by_cached_key(crate::rule_based::choose::size);
    let mut done: ExprMap<Expr> = ExprMap::default();
    let count = left.len();
    for (before, i) in left.into_iter().enumerate() {
        let rules = highest || before < WITH_RULES;
        let (found, used) = solved(c, &i, work / (count - before) as u64, rules)?;
        work -= used.min(work);
        if let Some(e) = found {
            done.insert(i, e);
        }
    }
    Ok(if done.is_empty() {
        value
    } else {
        c.xreplace_one(&value, &done)
    })
}
