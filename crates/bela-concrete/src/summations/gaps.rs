//! Parameter values at which the closed form of a series is not defined
//! though the series has a sum: `-log(1 - x)/x` is the sum of `x**k/(k + 1)`,
//! but not at `x = 0`.
use super::illegal::divergent_value;
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `value` of the sum of `f` over `limit` (`[i, a, b]`), an infinite series,
/// with the conditions that keep its gaps out; there the sum stays. A gap that
/// goes away when the form is cancelled is none.
pub(super) fn closed(c: &crate::Context, f: &Expr, limit: &[Expr; 3], value: Expr) -> Result<Expr> {
    let [i, a, b] = limit;
    let infinite = |e: &Expr| {
        matches!(
            e.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity)
        )
    };
    if !infinite(b) || infinite(a) || find(c, f, limit, &value).is_empty() {
        return Ok(value);
    }
    let truth = c.boolean(true);
    let cancelled = |e: Expr| {
        if held(&e) {
            e
        } else {
            c.cancel(&e, &[]).unwrap_or(e)
        }
    };
    let mut pieces = vec![];
    for (e, cond) in pieces_of(c, &value) {
        pieces.push((cancelled(e), cond));
    }
    let gaps = find(c, f, limit, &c.piecewise_new(pieces.clone(), true)?);
    if !gaps.is_empty() {
        // The forms as they were found, not the cancelled ones.
        pieces = pieces_of(c, &value);
        for (e, cond) in &mut pieces {
            if held(e) {
                continue;
            }
            let mut conditions = vec![cond.clone()];
            for (v, at) in gaps.iter().filter(|(v, at)| may_hold(c, cond, v, at)) {
                conditions.push(c.relational(Compound::Unequality, v, at)?);
            }
            *cond = c.and_or(true, conditions)?;
        }
        if !pieces.iter().any(|(_, cond)| *cond == truth) {
            pieces.push((c.sum1(f, i, a, b)?, truth));
        }
    }
    c.piecewise_new(pieces, true)
}

/// Whether `cond` isn't false at `v = at`.
fn may_hold(c: &crate::Context, cond: &Expr, v: &Expr, at: &Expr) -> bool {
    c.subs_(cond, v, at)
        .is_ok_and(|cond| cond != c.boolean(false))
}

/// Whether `e` still has a sum.
fn held(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Compound(Compound::Sum, _)))
}

/// The pieces of `value`, a factor of a `Piecewise` multiplied into each.
fn pieces_of(c: &crate::Context, value: &Expr) -> Vec<(Expr, Expr)> {
    let is_piecewise = |e: &Expr| matches!(e.node(), Node::Func(Func::Piecewise, _));
    let factors = c.make_mul_args(value);
    let (piecewise, others): (Vec<Expr>, Vec<Expr>) =
        factors.iter().cloned().partition(|e| is_piecewise(e));
    let [piecewise] = &piecewise[..] else {
        return vec![(value.clone(), c.boolean(true))];
    };
    let times = |e: &Expr| {
        let mut all = others.clone();
        all.push(e.clone());
        c.mul_(all)
    };
    piecewise
        .args()
        .iter()
        .map(|p| (times(&p.args()[0]), p.args()[1].clone()))
        .collect()
}

/// The parameters and their values at which `value` is not defined, but the
/// first term is. Only a zero of a denominator or in a logarithm can be one,
/// in a closed form whose condition can hold there.
fn find(c: &crate::Context, f: &Expr, [i, a, _]: &[Expr; 3], value: &Expr) -> Vec<(Expr, Expr)> {
    let Ok(first) = c.subs_(f, i, a) else {
        return vec![];
    };
    let parameters = c.free_symbols(f);
    let mut gaps: Vec<(Expr, Expr)> = vec![];
    let pieces = pieces_of(c, value);
    let nodes = pieces
        .iter()
        .filter(|(form, _)| !held(form))
        .flat_map(|(form, cond)| {
            let nodes = post_order(std::slice::from_ref(form));
            nodes.into_iter().map(move |n| (n, cond))
        });
    for (n, cond) in nodes {
        let zero = match n.node() {
            Node::Pow([base, power]) if facts(power).negative() == Some(true) => base,
            Node::Func(Func::Log, args) => &args[0],
            _ => continue,
        };
        for v in c.free_symbols(zero) {
            if v == *i || !parameters.contains(&v) {
                continue;
            }
            let Ok(points) = crate::ext::solve::solveset_complex(c, zero, &v) else {
                continue;
            };
            if crate::set_node::set_kind(&points) != Some(Compound::FiniteSet) {
                continue;
            }
            for at in c.elements(&points) {
                // A polar number isn't a value of the parameter.
                let polar = post_order(std::slice::from_ref(at))
                    .iter()
                    .any(|n| matches!(n.node(), Node::Func(Func::ExpPolar, _)));
                if polar || c.free_symbols(at).contains(i) || !may_hold(c, cond, &v, at) {
                    continue;
                }
                let undefined = |e: &Expr| c.subs_(e, &v, at).is_ok_and(|e| divergent_value(&e));
                let gap = (v.clone(), at.clone());
                if !gaps.contains(&gap) && undefined(value) && !undefined(&first) {
                    gaps.push(gap);
                }
            }
        }
    }
    gaps
}
