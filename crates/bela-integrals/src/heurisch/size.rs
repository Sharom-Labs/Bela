//! How large the ansatz of `heurisch` and its linear system become, before
//! they are made.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr, Node};
use crate::number::Number;

/// The most monomials of an ansatz. Of 473 integrals, the largest system with
/// a solution had 224 unknowns, and the largest one that was tried 1,365.
pub(super) const MOST_MONOMIALS: usize = 10_000;

/// The binomial coefficient of `n + k` over `k`, unless it is too large.
fn binomial(n: u64, k: u64) -> Option<usize> {
    let mut value = 1u128;
    for i in 1..=u128::from(n.min(k)) {
        // Exact: a product of `i` successive integers is divisible by `i!`.
        value = value.checked_mul(u128::from(n.max(k)) + i)? / i;
        usize::try_from(value).ok()?;
    }
    usize::try_from(value).ok()
}

/// The number of monomials of total degree at most `degree` in `variables`
/// variables, unless it is too large.
pub(super) fn monomials(variables: usize, degree: u64) -> Option<usize> {
    binomial(variables as u64, degree)
}

/// The largest expansion of a numerator ([`terms_within`]) for a linear system.
/// Each term is an expression of several hundred bytes. Of 473 integrals, the
/// largest one with a solution had 14,533, another one 51,177, and the next ones
/// 7 million and more.
const MOST_TERMS: usize = 200_000;

/// Whether the numerator `e` can be expanded for a linear system.
pub(super) fn can_expand(e: &Expr) -> bool {
    let power = |terms, n| binomial(terms as u64 - 1, n).unwrap_or(usize::MAX);
    terms_within(std::slice::from_ref(e), MOST_TERMS, power).is_some()
}

/// Domain inference subsequently expands each coefficient's numerator and
/// denominator. An opaque leaf is one term to the rebuild above but can hide
/// a product or a power of sums. Price that second expansion separately.
pub(super) fn opaque_coefficients_fit(c: &Context, coeffs: &[Expr]) -> bool {
    const EXPANSION_BUDGET: usize = 32_768;
    let parts: Vec<_> = coeffs
        .iter()
        .flat_map(|k| {
            let (n, d) = c.as_numer_denom(k);
            [n, d]
        })
        .collect();
    terms_within(&parts, EXPANSION_BUDGET, |terms, n| {
        terms.saturating_pow(u32::try_from(n).unwrap_or(u32::MAX))
    })
    .is_some()
}

/// The terms that expanding `parts` makes, counted once for each distinct
/// node and before like terms are collected; `None` above `budget`. A power
/// `n` of a sum of `terms` terms has `power(terms, n)`.
fn terms_within(
    parts: &[Expr],
    budget: usize,
    power: impl Fn(usize, u64) -> usize,
) -> Option<usize> {
    let mut counts = crate::hash::ExprMap::<usize>::default();
    let mut total = 0usize;
    for e in crate::traverse::post_order(parts) {
        let count = match e.node() {
            Node::Add(args) => args.iter().fold(0usize, |n, a| n.saturating_add(counts[a])),
            Node::Mul(args) => args.iter().fold(1usize, |n, a| n.saturating_mul(counts[a])),
            Node::Pow([base, exponent]) if counts[base] > 1 => exponent
                .as_number()
                .and_then(Number::as_integer)
                .map_or(1, |n| {
                    let n = n.to_i64().map_or(u64::MAX, i64::unsigned_abs);
                    power(counts[base], n)
                }),
            _ => 1,
        };
        total = total.checked_add(count).filter(|n| *n <= budget)?;
        counts.insert(e, count);
    }
    Some(total)
}

#[cfg(test)]
#[path = "size/tests.rs"]
mod tests;
