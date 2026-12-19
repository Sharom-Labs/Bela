//! Independent greatestness check for rational scalars and Q[x].
use crate::{Verdict, admissible, polynomial::Normalizer};
use num_integer::Integer;
use num_rational::BigRational as Q;
use num_traits::Zero;
use bela_core::Expr;

pub(crate) fn div_rem(mut a: Vec<Q>, b: &[Q], fuel: &mut usize) -> Option<(Vec<Q>, Vec<Q>)> {
    let lead = b.last()?;
    let mut quotient = vec![Q::zero(); (a.len() + 1).saturating_sub(b.len())];
    while a.len() >= b.len() {
        *fuel = fuel.checked_sub(b.len())?;
        let q = a.last()? / lead;
        let shift = a.len() - b.len();
        quotient[shift] = q.clone();
        for (z, c) in a[shift..].iter_mut().zip(b) {
            *z -= &q * c;
            if z.numer().bits().max(z.denom().bits()) > 8192 {
                return None;
            }
        }
        while a.last().is_some_and(Zero::is_zero) {
            a.pop();
        }
    }
    Some((quotient, a))
}

pub fn check_gcd(f: &Expr, g: &Expr, candidate: &Expr) -> Verdict {
    let unknown = |reason| Verdict::Unknown { reason };
    let proved = |method| Verdict::ProvenByExactCheck { method };
    if !f.same_context(g) || !f.same_context(candidate) {
        return unknown("unsupported mixed contexts");
    }
    fn rational(e: &Expr) -> Option<Q> {
        e.as_number()?.to_big_rational()
    }
    if let (Some(a), Some(b)) = (rational(f), rational(g)) {
        if [a.numer(), a.denom(), b.numer(), b.denom()]
            .iter()
            .any(|n| n.bits() > 8192)
        {
            return unknown("scalar gcd check budget exhausted");
        }
        let expected = Q::new(a.numer().gcd(b.numer()), a.denom().lcm(b.denom()));
        return if rational(candidate) == Some(expected) {
            proved("exact-scalar-euclidean-greatestness")
        } else {
            unknown("scalar gcd claim contradicted")
        };
    }
    let mut fuel = 1024;
    if ![f, g, candidate]
        .into_iter()
        .all(|e| admissible(e, false, 0, &mut fuel).is_ok())
    {
        return unknown("unsupported gcd domain");
    }
    let mut normal = Normalizer::default();
    let Ok(([a, b, d], true)) = normal.univariate([f, g, candidate]) else {
        return unknown("unsupported gcd domain or normalization budget");
    };
    if d.is_empty() {
        return if a.is_empty() && b.is_empty() {
            proved("zero-gcd")
        } else {
            unknown("zero gcd claim contradicted")
        };
    }
    let mut fuel = 16384;
    let Some(((mut a, ra), (mut b, rb))) = div_rem(a, &d, &mut fuel).zip(div_rem(b, &d, &mut fuel))
    else {
        return unknown("gcd remainder budget exhausted");
    };
    if !ra.is_empty() || !rb.is_empty() {
        return unknown("gcd divisibility claim contradicted");
    }
    // The last nonzero remainder generates the same ideal as the cofactors.
    // Only a unit proves their coprimality, hence greatestness of d.
    while !b.is_empty() {
        let Some((_, r)) = div_rem(a, &b, &mut fuel) else {
            return unknown("gcd remainder budget exhausted");
        };
        a = b;
        b = r;
    }
    if a.len() == 1 {
        proved("exact-polynomial-divisibility-and-coprime-cofactors")
    } else {
        unknown("gcd greatestness claim contradicted")
    }
}

#[cfg(test)]
#[path = "gcd/tests.rs"]
mod tests;
