//! Exact rational roots, including the branch selection in the claim.
use crate::{Verdict, local};
use num_rational::BigRational as Q;
use num_traits::Signed;
use bela_core::Expr;

#[derive(Clone, Copy, Debug)]
pub enum RootClaim {
    Square,
    Cube,
    Principal,
    Real,
}

pub fn check_typed_root(op: RootClaim, args: &[&Expr], candidate: &Expr) -> Verdict {
    use RootClaim::*;
    let unknown = Verdict::Unknown {
        reason: "unsupported bounded rational root or branch",
    };
    let (a, n) = match (op, args) {
        (Square, [a]) => (*a, 2),
        (Cube, [a]) => (*a, 3),
        (Principal | Real, [a, n]) => {
            let Some(n) = n
                .as_number()
                .and_then(|v| v.as_integer())
                .and_then(|v| v.to_i64())
                .filter(|n| (1..=16).contains(n))
            else {
                return unknown;
            };
            (*a, n as i32)
        }
        _ => return unknown,
    };
    if args.iter().any(|a| !a.same_context(candidate)) {
        return unknown;
    }
    let bounded =
        |e| local::rational(e).filter(|q: &Q| q.numer().bits().max(q.denom().bits()) <= 256);
    let (Some(a), Some(c)) = (bounded(a), bounded(candidate)) else {
        return unknown;
    };
    if a.is_negative() && !(n == 1 || matches!(op, Real) && n % 2 != 0) {
        return unknown;
    }
    const METHOD: &str = "exact rational power and unique root branch";
    if c.is_negative() != a.is_negative() {
        return local::equal(
            candidate,
            Q::from_integer(i32::from(a.is_negative()).into()),
            Q::from_integer(i32::from(c.is_negative()).into()),
            METHOD,
        );
    }
    local::equal(candidate, a, c.pow(n), METHOD)
}

#[cfg(test)]
#[path = "typed_root/tests.rs"]
mod tests;
