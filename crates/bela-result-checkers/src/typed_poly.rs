//! Scalar projections of bounded QQ[x] identities. All arithmetic is on
//! coefficient arrays, not the producer's polynomial objects.
use crate::{
    Verdict,
    gcd::div_rem,
    local,
    poly_cert::{multiply, polynomial},
};
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::Expr;

#[derive(Clone, Copy, Debug)]
pub enum PolynomialClaim {
    Degree,
    LeadingCoefficient,
    Quotient,
    Remainder,
    ExactQuotient,
    PseudoQuotient,
    PseudoRemainder,
    ExactPseudoQuotient,
    Inverse,
    SquareFreePart,
}

type Poly = Vec<Q>;

fn compare(like: &Expr, wanted: &[Q], actual: &[Q], method: &'static str) -> Verdict {
    let zero = Q::zero();
    for i in 0..wanted.len().max(actual.len()) {
        let a = wanted.get(i).unwrap_or(&zero);
        let b = actual.get(i).unwrap_or(&zero);
        if a != b {
            return local::equal(like, a.clone(), b.clone(), method);
        }
    }
    Verdict::ProvenByExactCheck { method }
}

fn square_free(f: &[Q], fuel: &mut usize) -> Option<Poly> {
    // In characteristic zero the monic square-free part is f/gcd(f,f').
    let mut a = f.to_vec();
    let mut b = f
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, c)| c * Q::from_integer(i.into()))
        .collect::<Vec<_>>();
    while !b.is_empty() {
        let (_, r) = div_rem(a, &b, fuel)?;
        a = b;
        b = r;
    }
    let (mut q, r) = div_rem(f.to_vec(), &a, fuel)?;
    if !r.is_empty() {
        return None;
    }
    let lead = q.last()?.clone();
    for t in &mut q {
        *t /= &lead;
    }
    Some(q)
}

fn check(op: PolynomialClaim, args: &[&Expr], candidate: &Expr) -> Option<Verdict> {
    use PolynomialClaim::*;
    let mut fuel = 16384;
    match (op, args) {
        (Degree | LeadingCoefficient | SquareFreePart, [a, x]) => {
            let f = polynomial(a, x)?;
            let lead = f.last()?; // No claim about degree or normalization of zero.
            if matches!(op, SquareFreePart) {
                if !lead.is_one() {
                    return None;
                }

                let value = polynomial(candidate, x)?;
                return Some(compare(
                    candidate,
                    &square_free(&f, &mut fuel)?,
                    &value,
                    "monic f/gcd(f,f') over QQ",
                ));
            }
            let wanted = if matches!(op, Degree) {
                Q::from_integer((f.len() - 1).into())
            } else {
                lead.clone()
            };
            Some(local::equal(
                candidate,
                wanted,
                local::rational(candidate)?,
                "exact normalized polynomial coefficients",
            ))
        }
        (op, [a, b, x]) => {
            let mut a = polynomial(a, x)?;
            let b = polynomial(b, x)?;
            let value = polynomial(candidate, x)?;
            let lead = b.last()?;
            if matches!(op, Inverse) {
                // A residue of degree < deg(b) with a*residue = 1 mod b is unique.
                if b.len() < 2 || value.len() >= b.len() {
                    return None;
                }
                let product = if a.is_empty() || value.is_empty() {
                    vec![]
                } else {
                    multiply(&a, &value, &mut fuel)?
                };
                let (_, r) = div_rem(product, &b, &mut fuel)?;
                return Some(compare(
                    candidate,
                    &[Q::one()],
                    &r,
                    "unique normalized modular inverse over QQ",
                ));
            }
            if matches!(op, PseudoQuotient | PseudoRemainder | ExactPseudoQuotient) {
                let scale = lead.pow((a.len() + 1).saturating_sub(b.len()) as i32);
                for v in &mut a {
                    *v *= &scale;
                    if v.numer().bits().max(v.denom().bits()) > 4096 {
                        return None;
                    }
                }
            }
            let (q, r) = div_rem(a, &b, &mut fuel)?;
            let (wanted, method) = match op {
                ExactQuotient | ExactPseudoQuotient if !r.is_empty() => return None,
                Quotient | ExactQuotient => (q, "unique QQ quotient"),
                Remainder => (r, "unique QQ remainder"),
                PseudoQuotient | ExactPseudoQuotient => {
                    (q, "unique leading-coefficient-scaled quotient")
                }
                PseudoRemainder => (r, "unique leading-coefficient-scaled remainder"),
                _ => return None,
            };
            Some(compare(candidate, &wanted, &value, method))
        }
        _ => None,
    }
}

pub fn check_typed_polynomial(op: PolynomialClaim, args: &[&Expr], candidate: &Expr) -> Verdict {
    if args.iter().all(|a| candidate.same_context(a))
        && let Some(verdict) = check(op, args, candidate)
    {
        return verdict;
    }
    Verdict::Unknown {
        reason: "unsupported bounded QQ[x] scalar claim",
    }
}

#[cfg(test)]
#[path = "typed_poly/tests.rs"]
mod tests;
