//! FiniteSet's canonical-key dictionary followed by a Python numeric set.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Expr;
use crate::python_hash::numeric_hash;

pub(super) fn numeric_round_trip(mut args: Vec<Expr>) -> Vec<Expr> {
    // Table traversal is observable only when the later numeric sort has
    // ties. Avoid salted hash callbacks for the usual strictly ordered set.
    if !has_numeric_tie(&args) {
        return args;
    }
    // With a Python host, include symbolic keys and their salted hashes in
    // the same table. They affect collisions and resize thresholds even
    // though only numeric ties retain the table's iteration order.
    if let Some(mut hashed) = args
        .iter()
        .map(|e| crate::python_hash::structural_hash(e).map(|h| (e.clone(), h)))
        .collect::<Option<Vec<_>>>()
    {
        hashed.reverse(); // input is already in ordered traversal
        return crate::python_hash::py_set_order_by(hashed, |(_, h)| *h)
            .into_iter()
            .map(|(e, _)| e)
            .collect();
    }
    // Hash-randomized symbolic keys have no portable CPython table order.
    // Their normal ordered path is unchanged; numeric keys are deterministic.
    if args.iter().any(|a| a.as_number().is_none()) {
        return args;
    }
    crate::order::ordered(&mut args);
    args.reverse();
    crate::python_hash::py_set_order_by(args, |e| numeric_hash(e.as_number().expect("number")))
}

/// Whether two of the numbers in `args` have the same value. Sorted by
/// value, equal numbers are neighbours: `O(n log n)` exact comparisons
/// rather than one per pair (a set of a thousand numbers made half a
/// million, each converting both sides to big rationals). Numbers are
/// finite reals compared exactly, which is a total order.
fn has_numeric_tie(args: &[Expr]) -> bool {
    let mut numbers: Vec<&crate::number::Number> =
        args.iter().filter_map(Expr::as_number).collect();
    if numbers.len() < 2 {
        return false;
    }
    numbers.sort_unstable_by(|a, b| a.cmp_value(b));
    numbers.windows(2).any(|w| w[0].cmp_value(w[1]).is_eq())
}

#[cfg(test)]
#[path = "finite_order/tests.rs"]
mod tests;
