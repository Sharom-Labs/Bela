//! Verify manual affine solving one substitution at a time. Expanding the
//! final residuals can duplicate a long chain of nested rational expressions.

use bela_core::ext::simplify_residual::exact_rational_nonzero_witness;

use crate::expr::{Context, Expr, Node};
use crate::hash::ExprSet;
use crate::solve::Sol;

fn plain_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(s) if s.given().is_empty()
        && s.subclass().is_none() && s.custom_assumptions().is_empty()
        && s.dummy_index().is_none() && !s.is_wild() && !s.is_wild_function())
}

/// Recognize a denominator-free exact affine system; prove each step by
/// isolating a variable with a coefficient proved not identically zero.
/// The resulting equations hold wherever all the pivots are defined and
/// nonzero. Because the parameters are independent and the pivots are
/// rational functions, their simultaneous generic domain is nonempty.
/// A singular or non-affine step declines to the regular manual solver.
pub(super) fn solve(c: &Context, eqs: &[Expr], unknowns: &[Expr]) -> Option<Sol> {
    if eqs.len() != unknowns.len()
        || !(8..=64).contains(&eqs.len())
        || !unknowns.iter().all(plain_symbol)
    {
        return None;
    }
    let nodes = crate::traverse::post_order(eqs);
    if nodes.len() > 1024
        || !nodes.iter().all(|e| match e.node() {
            Node::Add(_) | Node::Mul(_) => true,
            Node::Number(n) => n.is_exact(),
            Node::Symbol(_) => plain_symbol(e),
            _ => false,
        })
    {
        return None;
    }

    let mut pending: Vec<_> = eqs
        .iter()
        .map(|e| {
            c.lin_eq2dict(e, unknowns)?;
            let nvars = unknowns.iter().filter(|s| crate::util::has(e, s)).count();
            Some((
                nvars,
                crate::order::node_count(e),
                crate::order::sort_key(e),
                e.clone(),
            ))
        })
        .collect::<Option<_>>()?;
    pending.sort_by(|(n, count, key, _), (m, other, key2, _)| {
        n.cmp(m).then(count.total_cmp(other)).then(key.cmp(key2))
    });
    let mut equations: Vec<_> = pending.into_iter().map(|(_, _, _, e)| e).collect();
    let mut targets = unknowns.to_vec();
    let mut steps = Sol::with_capacity(eqs.len());
    let mut resolved = ExprSet::default();
    for index in 0..equations.len() {
        let (constant, mut terms) = c.lin_eq2dict(&equations[index], &targets)?;
        if terms.is_empty() || crate::traverse::post_order(&equations[index..=index]).len() > 2048 {
            return None;
        }
        // Match the manual solver's affine preference: the least involved
        // leading coefficient, then the usual expression sort order.
        terms.sort_by_cached_key(|(s, coefficient)| {
            (c.free_symbols(coefficient).len(), crate::order::sort_key(s))
        });
        let (x, pivot) = terms.remove(0);
        let nonzero = pivot
            .as_number()
            .is_some_and(|n| n.is_exact() && !n.is_zero())
            || exact_rational_nonzero_witness(c, &pivot);
        if !nonzero || !resolved.insert(x.clone()) {
            return None;
        }
        let mut rest = vec![constant];
        for (s, a) in terms {
            rest.push(c.mul([a, s]).ok()?);
        }
        let value = c.div(&c.neg(&c.add(rest).ok()?).ok()?, &pivot).ok()?;
        for e in &mut equations[index + 1..] {
            if crate::util::has(e, &x) {
                *e = c.subs(e, &x, &value).ok()?;
            }
        }
        targets.retain(|s| s != &x);
        steps.push((x, value));
    }
    let mut out = Sol::with_capacity(steps.len());
    for (x, value) in steps.into_iter().rev() {
        out.push((x, c.xreplace_pairs_pub(&value, &out)));
    }
    out.reverse();
    Some(out)
}
