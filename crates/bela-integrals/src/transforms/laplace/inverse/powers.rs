//! Powers in the inverse transform: factors with the same base as one power,
//! and the value at zero of an expression with powers of its variable.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::assume::{Fact, ask};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use bela_solvers::ode_helpers as u;

/// `f` with the factors that are powers of the same base in `s` written as one
/// power: `s*s**b` is `s**(b + 1)`. The table and the integration read a
/// product factor by factor, and none of their factors may be a power of
/// another one.
pub(super) fn combine_powers(c: &Context, f: &Expr, s: &Expr) -> Expr {
    if !matches!(f.node(), Node::Mul(_)) {
        return f.clone();
    }
    let mut powers: Vec<(Expr, Vec<Expr>)> = vec![];
    for x in u::args(f) {
        let (base, power) = match x.node() {
            Node::Pow([b, e]) if !u::has(e, s) => (b.clone(), e.clone()),
            _ => (x.clone(), c.one()),
        };
        match powers.iter_mut().find(|(b, _)| *b == base) {
            Some((_, es)) => es.push(power),
            None => powers.push((base, vec![power])),
        }
    }
    if powers.iter().all(|(_, es)| es.len() == 1) {
        return f.clone();
    }
    c.mul_(
        powers
            .into_iter()
            .map(|(b, es)| c.pow_(&b, &c.add_(es)))
            .collect(),
    )
}

/// The limit of `f` at `x = 0+` by substitution, and the condition under which
/// it holds: `x**(b - 1)` is 0 there if `re(b) > 1`. `None` if `f` isn't seen to
/// have a finite value.
pub(super) fn value_at_zero(c: &Context, f: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
    let mut terms = vec![];
    let mut conditions = vec![c.special(Special::True)];
    for term in u::add_args(c, &c.expand_mul_(f)) {
        let term = c.subs(&combine_powers(c, &term, x), x, &c.zero())?;
        let mut factors = vec![];
        let mut powers = vec![];
        for y in u::mul_args(c, &term) {
            match y.node() {
                Node::Pow([b, e]) if b.is_zero() => powers.push(e.clone()),
                _ => factors.push(y),
            }
        }
        let rest = c.mul_(factors);
        if ask(&rest, Fact::Finite) == Some(false)
            || u::has(&rest, &c.special(Special::NaN))
            || u::has(&rest, &c.special(Special::ComplexInfinity))
            // f(0) that has no value yet: it may be infinite.
            || !powers.is_empty() && has_value_at_zero(&rest)
        {
            return Ok(None);
        }
        if powers.is_empty() {
            terms.push(rest);
            continue;
        }
        for e in powers {
            // re(b - 1) > 0 as re(b) > 1.
            let (numbers, rest): (Vec<_>, Vec<_>) = u::add_args(c, &e)
                .into_iter()
                .partition(|y| ask(y, Fact::Real) == Some(true) && c.free_symbols(y).is_empty());
            let re = c.func(Func::Re, &[c.add_(rest)])?;
            let least = c.neg_(&c.add_(numbers));
            let vanishes = c.relational(Compound::StrictGreaterThan, &re, &least)?;
            if u::is_false(&vanishes) {
                return Ok(None);
            }
            conditions.push(vanishes);
        }
    }
    Ok(Some((c.add_(terms), c.and_or(true, conditions)?)))
}

fn has_value_at_zero(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(_, a) if a.iter().any(Expr::is_zero)))
}
