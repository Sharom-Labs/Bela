//! The intervals of a condition with many inequalities in one variable.
//!
//! `Piecewise._intervals` reads them off the disjunctive normal form of the
//! conjunctive one. For `k` separate intervals that takes `k**(2**k)` steps:
//! `Abs(sin(4*x))` for `0 < x < 7` never got there. Between two neighboring
//! bounds no inequality changes, so one evaluation in each cell is enough.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::traverse::post_order;

/// From this many inequalities on. Below it the normal forms are cheap, and the
/// intervals keep the order that they give.
const MANY: usize = 7;

/// `x < bound`, or its negation with `above`; `closed` includes the bound.
struct Side {
    at: usize,
    above: bool,
    closed: bool,
}

impl Side {
    /// Its truth at a position: cell `i`, which ends at bound `i`, is `2*i`, and
    /// bound `i` is `2*i + 1`.
    fn holds(&self, position: usize) -> bool {
        let bound = 2 * self.at + 1;
        match position.cmp(&bound) {
            std::cmp::Ordering::Less => !self.above,
            std::cmp::Ordering::Equal => self.closed,
            std::cmp::Ordering::Greater => self.above,
        }
    }
}

/// `(x's bound, whether x is above it, whether the bound is included)`.
fn side(e: &Expr, x: &Expr) -> Option<(Expr, bool, bool)> {
    let Node::Compound(k, a) = e.node() else {
        return None;
    };
    let (less, closed) = match k {
        Compound::StrictLessThan => (true, false),
        Compound::LessThan => (true, true),
        Compound::StrictGreaterThan => (false, false),
        Compound::GreaterThan => (false, true),
        _ => return None,
    };
    if a[0] == *x {
        Some((a[1].clone(), !less, closed))
    } else if a[1] == *x {
        Some((a[0].clone(), less, closed))
    } else {
        None
    }
}

/// `a < b` for two numbers, if that is decided.
fn less(c: &Context, a: &Expr, b: &Expr) -> Result<Option<bool>> {
    let r = c.relational(Compound::StrictLessThan, a, b)?;
    Ok(match r.node() {
        Node::Special(Special::True) => Some(true),
        Node::Special(Special::False) => Some(false),
        _ => None,
    })
}

/// The open intervals of `x` where `cond` holds, in order, if it combines many
/// inequalities between `x` and numbers. `None` otherwise, or if it holds at a
/// single point outside of them.
pub(crate) fn many_intervals(
    c: &Context,
    cond: &Expr,
    x: &Expr,
) -> Result<Option<Vec<(Expr, Expr)>>> {
    let nodes = post_order(std::slice::from_ref(cond));
    if nodes.len() < MANY {
        return Ok(None);
    }
    let mut leaves: Vec<(Expr, Side)> = vec![];
    let mut bounds: Vec<Expr> = vec![];
    for n in &nodes {
        let Some((bound, above, closed)) = side(n, x) else {
            continue;
        };
        if leaves.iter().any(|(leaf, _)| leaf == n) {
            continue;
        }
        if !c.free_symbols(&bound).is_empty()
            || matches!(
                bound.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity | Special::NaN)
            )
        {
            return Ok(None);
        }
        let mut at = 0;
        while at < bounds.len() && bounds[at] != bound {
            match less(c, &bounds[at], &bound)? {
                Some(true) => at += 1,
                Some(false) => break,
                None => return Ok(None),
            }
        }
        if at == bounds.len() || bounds[at] != bound {
            if at < bounds.len() && less(c, &bound, &bounds[at])? != Some(true) {
                // Equal, in another form.
                return Ok(None);
            }
            bounds.insert(at, bound);
            for (_, other) in &mut leaves {
                if other.at >= at {
                    other.at += 1;
                }
            }
        }
        leaves.push((n.clone(), Side { at, above, closed }));
    }
    if leaves.len() < MANY {
        return Ok(None);
    }
    let mut truth = vec![];
    for position in 0..=2 * bounds.len() {
        match holds(cond, &leaves, position) {
            Some(value) => truth.push(value),
            None => return Ok(None),
        }
    }
    let mut out = vec![];
    let mut start = None;
    for cell in 0..=bounds.len() {
        let low = cell.checked_sub(1);
        let low_bound = || {
            low.map_or_else(
                || c.special(Special::NegativeInfinity),
                |i| bounds[i].clone(),
            )
        };
        if truth[2 * cell] {
            start.get_or_insert_with(low_bound);
            if cell == bounds.len() {
                let start = start.take().expect("an open interval");
                out.push((start, c.special(Special::Infinity)));
            } else if !truth[2 * cell + 1] {
                out.push((
                    start.take().expect("an open interval"),
                    bounds[cell].clone(),
                ));
            }
        } else if let Some(start) = start.take() {
            out.push((start, low_bound()));
        } else if low.is_some_and(|i| truth[2 * i + 1]) {
            return Ok(None);
        }
    }
    Ok(Some(out))
}

/// The truth of `cond` at a position (see [`Side::holds`]).
fn holds(cond: &Expr, leaves: &[(Expr, Side)], position: usize) -> Option<bool> {
    match cond.node() {
        Node::Special(Special::True) => Some(true),
        Node::Special(Special::False) => Some(false),
        Node::Compound(k @ (Compound::And | Compound::Or), args) => {
            let all = *k == Compound::And;
            for a in args.iter() {
                if holds(a, leaves, position)? != all {
                    return Some(!all);
                }
            }
            Some(all)
        }
        Node::Compound(Compound::Not, a) => Some(!holds(&a[0], leaves, position)?),
        _ => leaves
            .iter()
            .find(|(leaf, _)| leaf == cond)
            .map(|(_, s)| s.holds(position)),
    }
}
