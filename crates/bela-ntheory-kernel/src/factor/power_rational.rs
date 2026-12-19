//! `perfect_power` for any rational: SymPy's handling of a negative `n`
//! (an odd exponent of the positive power) and of a `Rational` (a common
//! exponent of the numerator and denominator powers), over the integer
//! [`perfect_power`].

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _};

use super::power::perfect_power;
use crate::generate::primes_in;
use crate::primetest::isprime_u64;

/// A rational `p/q` (`q > 0`) as a numerator and denominator.
pub type Ratio = (BigInt, BigInt);

fn pow(b: &BigInt, e: u64) -> BigInt {
    num_traits::pow(b.clone(), e as usize)
}

/// `perfect_power(p/q, candidates, big, factor)`: `((bp, bq), e)` with
/// `(bp/bq)**e == p/q` and `e > 1`, or None (SymPy's `False`). `q` is
/// positive and prime to `p`; for an integer it is 1. SymPy treats an
/// empty `candidates` as none given except for a negative `n`.
pub fn perfect_power_rational(
    p: &BigInt,
    q: &BigInt,
    candidates: Option<&[u64]>,
    big_: bool,
    factor: bool,
) -> Option<(Ratio, u64)> {
    if p.is_negative() {
        let np = -p;
        let Some(cands) = candidates else {
            let ((bp, bq), e) = perfect_power_rational(&np, q, None, true, factor)?;
            // the largest odd exponent: `e2 = e & -e`
            let e2 = e & e.wrapping_neg();
            let (bp, bq, e) = (pow(&bp, e2), pow(&bq, e2), e / e2);
            if e <= 1 {
                return None;
            }
            if big_ || isprime_u64(e) {
                return Some(((-bp, bq), e));
            }
            return primes_in(3, e + 1)
                .into_iter()
                .find(|pr| e % pr == 0)
                .map(|pr| ((-pow(&bp, e / pr), pow(&bq, e / pr)), pr));
        };
        let odd: Vec<u64> = cands.iter().copied().filter(|i| i % 2 == 1).collect();
        if odd.is_empty() {
            return None;
        }
        let ((bp, bq), e) = perfect_power_rational(&np, q, Some(&odd), big_, factor)?;
        return Some(((-bp, bq), e));
    }
    if !q.is_one() {
        if p.is_one() {
            let ((b, _), e) = perfect_power_rational(q, &BigInt::one(), candidates, big_, factor)?;
            return Some(((BigInt::one(), b), e));
        }
        let one = BigInt::one();
        let ((nb, _), ne) = perfect_power_rational(p, &one, None, true, factor)?;
        let ((db, _), de) = perfect_power_rational(q, &one, None, true, factor)?;
        let tuple = |x: u64| ((pow(&nb, ne / x), pow(&db, de / x)), x);
        if let Some(cands) = candidates.filter(|c| !c.is_empty()) {
            let valid: Vec<u64> = cands
                .iter()
                .copied()
                .filter(|&i| i != 0 && ne % i == 0 && de % i == 0)
                .collect();
            let pick = if big_ {
                valid.iter().max()
            } else {
                valid.iter().min()
            };
            return pick.map(|&x| tuple(x));
        }
        let g = ne.gcd(&de);
        if g == 1 {
            return None;
        }
        if big_ {
            return Some(tuple(g));
        }
        return primes_in(2, g + 1)
            .into_iter()
            .find(|pr| g % pr == 0)
            .map(tuple);
    }
    let cands = candidates.map(|c| {
        let mut v = c.to_vec();
        v.sort_unstable();
        v.dedup();
        v
    });
    perfect_power(p, cands.as_deref(), big_, factor).map(|(b, e)| ((b, BigInt::one()), e))
}

#[cfg(test)]
#[path = "power_rational/tests.rs"]
mod tests;
