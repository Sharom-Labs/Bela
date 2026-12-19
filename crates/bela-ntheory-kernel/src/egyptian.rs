//! `sympy.ntheory.egyptian_fraction`: unit fraction expansions of `x/y`
//! by the greedy, Graham-Jewett, Takenouchi and Golomb algorithms.

use num_bigint::{BigInt, Sign};
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use crate::util::invert;

/// Why [`greedy_checked`] stops where SymPy's recursion raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GreedyError {
    /// `(-y) % x` with `x == 0`: `ZeroDivisionError`.
    ZeroDivision,
    /// One recursion per term past Python's default limit:
    /// `RecursionError` (`egypt_greedy(10**20, 4)` would take ~10**19).
    Recursion,
}

/// The recursion depth `egypt_greedy` reaches under Python's default
/// limit of 1000 frames, a few of them the caller's.
const GREEDY_DEPTH: usize = 990;

/// `egypt_greedy(x, y)` for any integers, with SymPy's errors.
pub fn greedy_checked(x: &BigInt, y: &BigInt) -> Result<Vec<BigInt>, GreedyError> {
    let (mut x, mut y) = (x.clone(), y.clone());
    let mut out = vec![];
    loop {
        if x.is_one() {
            out.push(y);
            return Ok(out);
        }
        if x.is_zero() {
            return Err(GreedyError::ZeroDivision);
        }
        if out.len() >= GREEDY_DEPTH {
            return Err(GreedyError::Recursion);
        }
        let a = (-&y).mod_floor(&x);
        let q = y.div_floor(&x) + 1;
        let b = &y * &q;
        let c = a.gcd(&b);
        out.push(q);
        if c > BigInt::one() {
            x = &a / &c;
            y = &b / &c;
        } else {
            x = a;
            y = b;
        }
    }
}

/// `egypt_greedy(x, y)`.
pub fn greedy(x: &BigInt, y: &BigInt) -> Vec<BigInt> {
    let (mut x, mut y) = (x.clone(), y.clone());
    let mut out = vec![];
    loop {
        if x.is_one() {
            out.push(y);
            return out;
        }
        let a = (-&y).mod_floor(&x);
        let q = y.div_floor(&x) + 1;
        let b = &y * &q;
        let c = a.gcd(&b);
        out.push(q);
        if c > BigInt::one() {
            x = &a / &c;
            y = &b / &c;
        } else {
            x = a;
            y = b;
        }
    }
}

fn first_duplicate(l: &[BigInt]) -> Option<usize> {
    (0..l.len().saturating_sub(1)).find(|&i| l[i] == l[i + 1])
}

fn sorted(mut l: Vec<BigInt>) -> Vec<BigInt> {
    l.sort();
    l
}

/// Exhausting the expansion's allocation budget is a host `MemoryError`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllocationError;

// Bound estimated denominator storage before cloning or multiplying. A
// fallible vector allocation alone is insufficient on overcommitting systems:
// reservation can succeed and the process can die when the pages are filled.
const MAX_WORK_BYTES: u128 = 64 * 1024 * 1024;

fn check_allocation(len: usize, bits: u64) -> Result<(), AllocationError> {
    let slots = len as u128 * (size_of::<BigInt>() + size_of::<usize>()) as u128;
    if slots + u128::from(bits).div_ceil(8) > MAX_WORK_BYTES {
        Err(AllocationError)
    } else {
        Ok(())
    }
}

fn initial_denominators(x: &BigInt, y: &BigInt) -> Result<(Vec<BigInt>, u64), AllocationError> {
    // Python's range(negative) is empty; a positive unaddressable count is
    // not. Previously both silently became zero, or vec![..; count] aborted.
    let count = if x.sign() == Sign::Minus {
        0
    } else {
        x.to_usize().ok_or(AllocationError)?
    };
    let bits = y.bits().checked_mul(count as u64).ok_or(AllocationError)?;
    check_allocation(count, bits)?;
    let mut out = Vec::new();
    out.try_reserve_exact(count).map_err(|_| AllocationError)?;
    out.resize_with(count, || y.clone());
    Ok((out, bits))
}

/// `egypt_graham_jewett(x, y)`, with bounded, fallible allocation.
pub fn graham_jewett(x: &BigInt, y: &BigInt) -> Result<Vec<BigInt>, AllocationError> {
    let (mut l, mut bits) = initial_denominators(x, y)?;
    loop {
        // Equal integers are interchangeable; unstable sorting needs no
        // temporary allocation proportional to the growing list.
        l.sort_unstable();
        let Some(i) = first_duplicate(&l) else {
            return Ok(l);
        };
        let len = l.len().checked_add(1).ok_or(AllocationError)?;
        let next_bits = bits
            .saturating_add(l[i].bits().saturating_mul(2))
            .saturating_add(2);
        check_allocation(len, next_bits)?;
        l.try_reserve(1).map_err(|_| AllocationError)?;
        let next: BigInt = &l[i] + 1;
        let product = &l[i] * &next;
        bits = bits - l[i + 1].bits() + next.bits() + product.bits();
        l[i + 1] = next;
        l.push(product);
    }
}

/// `egypt_takenouchi(x, y)`, with bounded, fallible allocation.
pub fn takenouchi(x: &BigInt, y: &BigInt) -> Result<Vec<BigInt>, AllocationError> {
    if *x == BigInt::from(3) {
        if y.is_even() {
            check_allocation(2, y.bits().saturating_mul(2))?;
            return Ok(vec![y / 2, y.clone()]);
        }
        check_allocation(3, y.bits().saturating_mul(4).saturating_add(2))?;
        let i: BigInt = (y - 1) / 2;
        let j: BigInt = &i + 1;
        let k: BigInt = &j + &i;
        let jk = &j * &k;
        return Ok(vec![j, k, jk]);
    }
    let (mut l, mut bits) = initial_denominators(x, y)?;
    loop {
        l.sort_unstable();
        let Some(i) = first_duplicate(&l) else {
            return Ok(l);
        };
        let k = l[i].clone();
        if k.is_even() {
            let half: BigInt = &k / 2;
            bits = bits - l[i].bits() - l[i + 1].bits() + half.bits();
            l[i] = half;
            l.remove(i + 1);
        } else {
            check_allocation(l.len(), bits.saturating_add(k.bits()).saturating_add(2))?;
            let half: BigInt = (&k + 1) / 2;
            let product = &k * &half;
            bits = bits - l[i].bits() - l[i + 1].bits() + half.bits() + product.bits();
            l[i] = half;
            l[i + 1] = product;
        }
    }
}

/// `egypt_golomb(x, y)` for `0 < x < y` coprime (as `egypt_fraction`
/// calls it).
pub fn golomb(x: &BigInt, y: &BigInt) -> Vec<BigInt> {
    try_golomb(x, y).expect("0 < x < y coprime")
}

/// Why `ZZ.invert(a, b)` fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvertError {
    /// `NotInvertible("zero divisor")`: `gcd(a, b) != 1`.
    NotInvertible,
    /// `ZeroDivisionError`: `s % 0` for `b = 0`, `a = ±1`.
    ZeroDivision,
}

/// `ZZ.invert(a, b)`: `s % b` for `gcdex(a, b) = (s, t, 1)`, the result
/// taking the sign of `b` as Python's `%` does.
pub fn zz_invert(a: &BigInt, b: &BigInt) -> Result<BigInt, InvertError> {
    if b.is_zero() {
        return Err(if a.magnitude().is_one() {
            InvertError::ZeroDivision
        } else {
            InvertError::NotInvertible
        });
    }
    let r = invert(a, b).ok_or(InvertError::NotInvertible)?;
    Ok(if b.sign() == Sign::Minus && !r.is_zero() {
        r + b
    } else {
        r
    })
}

/// `egypt_golomb(x, y)` on any integers, failing where SymPy's does.
pub fn try_golomb(x: &BigInt, y: &BigInt) -> Result<Vec<BigInt>, InvertError> {
    if x.is_one() {
        return Ok(vec![y.clone()]);
    }
    let xp = zz_invert(x, y)?;
    let mut rv = vec![&xp * y];
    let next: BigInt = x * &xp - 1;
    rv.extend(try_golomb(&next.div_floor(y), &xp)?);
    Ok(sorted(rv))
}

/// `egypt_harmonic(x/y)`: the denominators `1, 2, ..., d` while their
/// unit fractions sum to at most `x/y`, and the remainder `(p, q)`.
pub fn harmonic(x: &BigInt, y: &BigInt) -> (Vec<BigInt>, (BigInt, BigInt)) {
    let mut rv = vec![];
    // acc = an/ad.
    let (mut an, mut ad) = (BigInt::zero(), BigInt::one());
    let mut d = BigInt::one();
    loop {
        // acc + 1/d <= x/y
        let nn = &an * &d + &ad;
        let nd = &ad * &d;
        if &nn * y > x * &nd {
            break;
        }
        let g = nn.gcd(&nd);
        an = nn / &g;
        ad = nd / &g;
        rv.push(d.clone());
        d += 1;
    }
    let rn = x * &ad - &an * y;
    let rd = y * &ad;
    let g = rn.gcd(&rd);
    let (rn, rd) = if g.is_zero() {
        (rn, rd)
    } else {
        (rn / &g, rd / &g)
    };
    (rv, (rn, rd))
}

#[cfg(test)]
#[path = "egyptian/tests.rs"]
mod tests;
