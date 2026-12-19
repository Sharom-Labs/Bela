//! The order printers list the terms of a sum in (the `order` setting).

use std::cmp::Ordering;

use crate::expr::{Compound, Expr, Node};
use crate::number::Number;
pub use crate::order::{compare, ordered_terms, ordered_terms_with, sympy_args};

use super::settings::PrintOrder;

/// `Printer._as_ordered_terms(e, order)`: the terms of `e` (a sum, or a
/// single term) in the printer's order.
pub fn terms_in_order(e: &Expr, order: PrintOrder) -> Vec<Expr> {
    match order {
        PrintOrder::Default => ordered_terms(e),
        PrintOrder::Monomial(o, rev) => ordered_terms_with(e, Some((o, rev))),
        PrintOrder::Unordered => match e.node() {
            Node::Add(_) => sympy_args(e),
            _ => vec![e.clone()],
        },
        PrintOrder::Old => {
            let mut terms = match e.node() {
                Node::Add(_) => sympy_args(e),
                _ => vec![e.clone()],
            };
            terms.sort_by(compare_pretty);
            terms
        }
    }
}

/// The exponent `p3` in a match of `e` against `p1*p2**p3`.
fn power_of(e: &Expr) -> Option<Expr> {
    let c = e.context();
    let wild = |n: &str| c.wild(n, &[], vec![], vec![]).ok();
    let (p1, p2, p3) = (wild("p1")?, wild("p2")?, wild("p3")?);
    let pattern = c.mul([p1, c.pow(&p2, &p3).ok()?]).ok()?;
    let m = c.pattern_match(e, &pattern, false).ok()??;
    m.0.into_iter().find(|(k, _)| *k == p3).map(|(_, v)| v)
}

/// `Printer._compare_pretty(a, b)`, the `'old'` order: `Order` last,
/// rationals by value, then by the exponent of the last power in a term,
/// with ties broken by `Basic.compare`.
pub fn compare_pretty(a: &Expr, b: &Expr) -> Ordering {
    let is_order = |e: &Expr| matches!(e.node(), Node::Compound(Compound::Order, _));
    match (is_order(a), is_order(b)) {
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    let fraction = |e: &Expr| match e.as_number() {
        Some(n @ (Number::Integer(_) | Number::Rational(_))) => n.as_fraction(),
        _ => None,
    };
    if let (Some((pa, qa)), Some((pb, qb))) = (fraction(a), fraction(b)) {
        return pa.mul(&qb).cmp(&pb.mul(&qa));
    }
    if let Some(a3) = power_of(a)
        && let Some(b3) = power_of(b)
    {
        let c = compare(&a3, &b3);
        if c != Ordering::Equal {
            return c;
        }
    }
    compare(a, b)
}

/// `e.as_ordered_factors()`: the commutative factors sorted, a negative
/// leading number split off as -1 (`args_cnc(split_1=True)`), then the
/// noncommutative factors in order.
pub fn ordered_factors(e: &Expr) -> Vec<Expr> {
    let c = e.context();
    let (mut factors, nc) = c.args_cnc_split(e);
    crate::order::sort_factors(&mut factors);
    factors.extend(nc);
    factors
}
