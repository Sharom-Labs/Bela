//! Cutting a set of candidates down to the solutions of the original
//! equation, for methods that can add solutions: clearing radicals, and
//! combining logarithms.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::Context;
use crate::assume::Fact;
use crate::assume::facts;
use crate::checksol::CheckOpts;
use crate::error::Result;
use crate::expr::{Compound, Expr, Node};
use crate::set_node::{is_finiteset, set_kind};
use crate::traverse::has_float;
use crate::util::has;

/// Whether `e` is zero for all values of its parameters (`Some(true)`), for
/// none of them (`Some(false)`), or possibly for some.
pub(crate) fn vanishes(c: &Context, e: &Expr) -> Result<Option<bool>> {
    if crate::assume::is_number(e) && !has_float(e) {
        return c.vanishes(e);
    }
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

/// `f` at a general member of an infinite set: `f(g(n))` with an integer `n`
/// for the values of `g`, and otherwise `f` of a symbol with the sign that the
/// members of an interval have.
fn at_general_member(
    c: &Context,
    f: &Expr,
    symbol: &Expr,
    candidates: &Expr,
) -> Result<Option<Expr>> {
    let args = candidates.args();
    let general = match set_kind(candidates) {
        Some(Compound::ImageSet) => {
            let variables = c.lambda_variables(&args[0])?;
            let [variable] = variables.as_slice() else {
                return Ok(None);
            };
            let integers = c.set_singleton(Compound::Integers);
            if args.len() != 2 || c.set_is_subset(&args[1], &integers)? != Some(true) {
                return Ok(None);
            }
            let (_, member) = c.lambda_parts(&args[0])?;
            let n = c.dummy(Some("n"), &[(Fact::Integer, true)], None)?;
            c.subs(&member, variable, &n)?
        }
        Some(Compound::Interval) => {
            let mut known = vec![(Fact::Real, true)];
            if facts(&args[0]).nonnegative() == Some(true) {
                known.push((Fact::Nonnegative, true));
            }
            if facts(&args[1]).nonpositive() == Some(true) {
                known.push((Fact::Nonpositive, true));
            }
            c.dummy(Some("x"), &known, None)?
        }
        _ => symbol.clone(),
    };
    c.subs(f, symbol, &general).map(Some)
}

/// The most choices of branches that are tried.
const BRANCHES: i64 = 81;

/// Whether `f = 0` holds at `candidate`, an exact solution of the equation
/// that clearing the radicals of `f` gives. That one says that `f`, with some
/// root of each radicand in place of the principal one, is zero. If all other
/// choices give other numbers, the principal roots are those that solve it.
fn solves_on_no_other_branch(
    c: &Context,
    f: &Expr,
    symbol: &Expr,
    candidate: &Expr,
) -> Result<bool> {
    let mut radicals: Vec<(Expr, i64)> = vec![];
    let nodes = crate::traverse::post_order(std::slice::from_ref(f));
    let root = |e: &Expr| -> Option<(Expr, i64)> {
        let Node::Pow([base, exponent]) = e.node() else {
            return None;
        };
        let q = exponent.as_number()?.as_fraction()?.1.to_i64()?;
        (q > 1 && has(base, symbol)).then(|| (base.clone(), q))
    };
    let mut count: i64 = 1;
    for radical in nodes.iter().filter_map(root) {
        if !radicals.contains(&radical) {
            count = count.saturating_mul(radical.1);
            radicals.push(radical);
        }
    }
    if radicals.is_empty() || count > BRANCHES {
        return Ok(false);
    }
    let turn = |k: i64, q: i64| c.pow(&c.int(-1), &c.rational(2 * k, q)?);
    for choice in 1..count {
        crate::interrupt::check_work()?;
        let mut rest = choice;
        let mut turns = crate::hash::ExprMap::default();
        for (base, q) in &radicals {
            turns.insert(c.pow(base, &c.rational(1, *q)?)?, (rest % q, *q));
            rest /= q;
        }
        // The value of every node, from the inside out.
        let mut values: crate::hash::ExprMap<Expr> = crate::hash::ExprMap::default();
        for n in &nodes {
            let value = if n == symbol {
                candidate.clone()
            } else if !has(n, symbol) {
                n.clone()
            } else {
                let parts = n.args().iter().map(|a| values[a].clone()).collect();
                let value = c.rebuild(n.node(), parts)?;
                match root(n) {
                    Some((base, q)) => {
                        let (k, _) = turns[&c.pow(&base, &c.rational(1, q)?)?];
                        let p = n.args()[1].as_number().and_then(|e| e.as_fraction());
                        let p = p.and_then(|(p, _)| p.to_i64()).unwrap_or(1);
                        c.mul([turn(k * p, q)?, value])?
                    }
                    None => value,
                }
            };
            values.insert(n.clone(), value);
        }
        if !c.has_value_other_than_zero(&values[f])? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The members of `candidates` that solve `f = 0`. A member that can't be
/// decided, or an infinite set for which the equation is not proved, keeps the
/// equation as its condition. `cleared` tells that the candidates are exact
/// solutions of `f = 0` without its radicals.
pub(crate) fn solutions_among(
    c: &Context,
    f: &Expr,
    symbol: &Expr,
    candidates: &Expr,
    domain: &Expr,
    cleared: bool,
) -> Result<Expr> {
    let conditional = |base: &Expr| -> Result<Expr> {
        let equation = c.relational(Compound::Equality, f, &c.zero())?;
        c.condition_set(symbol, &equation, base)
    };
    match set_kind(candidates) {
        Some(Compound::EmptySet) => Ok(candidates.clone()),
        Some(Compound::ConditionSet) => conditional(domain),
        Some(Compound::Complement) => {
            let kept = solutions_among(c, f, symbol, &candidates.args()[0], domain, cleared)?;
            c.set_complement(&kept, &candidates.args()[1], true)
        }
        Some(Compound::Union) => {
            let parts = candidates
                .args()
                .iter()
                .map(|part| solutions_among(c, f, symbol, part, domain, cleared))
                .collect::<Result<Vec<_>>>()?;
            c.set_union(parts, true)
        }
        _ if is_finiteset(candidates) => {
            let (mut solutions, mut open) = (vec![], vec![]);
            for candidate in c.elements(candidates).to_vec() {
                let there = c.subs(f, symbol, &candidate)?;
                let number = crate::assume::is_number(&there) && !has_float(&there);
                let solves = if number && c.has_value_other_than_zero(&there)? {
                    Some(false)
                } else if number
                    && cleared
                    && c.has_only_zero_digits(&there)
                    && solves_on_no_other_branch(c, f, symbol, &candidate)?
                {
                    Some(true)
                } else {
                    vanishes(c, &there)?
                };
                match solves {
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
        _ => {
            let solves = match at_general_member(c, f, symbol, candidates)? {
                Some(value) => vanishes(c, &value)?,
                None => None,
            };
            match solves {
                Some(true) => Ok(candidates.clone()),
                Some(false) => Ok(c.empty_set()),
                None => conditional(candidates),
            }
        }
    }
}
