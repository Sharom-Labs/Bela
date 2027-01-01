//! The counting kernels of `nC`, `nP`, `nT`, `nD` and `stirling`
//! (`sympy/functions/combinatorial/numbers.py`), on plain integers. The
//! Python functions keep SymPy's argument handling and call these.

use std::collections::HashMap;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::gamma::int_factorial;
use super::seq;

/// The Stirling number `S(n, k)` of the second kind, or the unsigned one
/// of the first kind. `None` once the computation is stopped, and for a table
/// that is too large for any computer.
pub fn stirling(n: u64, k: u64, first_kind: bool) -> Option<BigInt> {
    if k > n {
        return Some(BigInt::zero());
    }
    // With r = n - k, v(r, m) = w*v(r - 1, m) + v(r, m - 1) for the number of
    // m + r items in m sets, where w is m, or m + r - 1 for the first kind.
    // Also v(0, m) = 1, and v(r, 0) = 0 for r > 0. Only the entries along the
    // shorter side of the table are kept.
    let r = n - k;
    let (short, long) = (r.min(k), r.max(k));
    if short > MAX_STIRLING_SIDE {
        return None;
    }
    if short == 0 {
        // All items apart, or no sets for them.
        return Some(BigInt::from(u8::from(r == 0)));
    }
    let along_r = r <= k;
    let mut line: Vec<BigInt> = (0..=short)
        .map(|i| BigInt::from(u8::from(!along_r || i == 0)))
        .collect();
    for j in 1..=long {
        if !along_r {
            line[0] = BigInt::zero();
        }
        for i in 1..=short {
            if bela_par::work::stop() {
                return None;
            }
            let (ri, mi) = if along_r { (i, j) } else { (j, i) };
            let weight = if first_kind { mi + ri - 1 } else { mi };
            let i = i as usize;
            // The entry before in the line, and the one of the line before.
            line[i] = if along_r {
                BigInt::from(weight) * &line[i - 1] + &line[i]
            } else {
                BigInt::from(weight) * &line[i] + &line[i - 1]
            };
        }
    }
    line.pop()
}

/// A table with both sides longer than this has more than 2**56 entries.
const MAX_STIRLING_SIDE: u64 = 1 << 28;

/// `_nT(n, k)`: the partitions of `n` into exactly `k` positive parts.
pub fn partitions_into(n: i64, k: i64) -> BigInt {
    if k > n || k < 0 {
        return BigInt::zero();
    }
    if k == n || k == 1 {
        return BigInt::one();
    }
    if k == 0 {
        return BigInt::zero();
    }
    if k == 2 {
        return BigInt::from(n / 2);
    }
    if k == 3 {
        // Exact nearest integer to n^2/12, with no floating arithmetic.
        return BigInt::from((n as u128 * n as u128 + 3) / 12);
    }
    let d = (n - k) as u64;
    // Remove one item from each part, then conjugate: the remainder is a
    // partition of d whose largest part is at most k.
    if let Some(count) = seq::partition_bounded(d, k as u64) {
        return count;
    }
    let d = d as usize;
    let mut coefficients = vec![BigInt::zero(); d + 1];
    coefficients[0] = BigInt::one();
    for part in 1..=(k as usize).min(d) {
        for sum in part..=d {
            let (earlier, current) = coefficients.split_at_mut(sum);
            current[0] += &earlier[sum - part];
        }
    }
    coefficients.pop().expect("nonempty")
}

/// The public `nP` length-domain error, before inspecting the input items.
///
/// A frontend supplies its fallible comparison protocol, not an eagerly
/// extracted integer: checking the sign must neither coerce `k` nor suppress
/// comparison errors. The engine owns the domain boundary and diagnostic.
/// Private `_nP` kernels intentionally retain their negative-length behavior.
pub fn permutation_length_error<T, E>(
    k: Option<T>,
    less_than: impl FnOnce(T, i64) -> Result<bool, E>,
) -> Result<Option<&'static str>, E> {
    let Some(k) = k else {
        return Ok(None);
    };
    Ok(less_than(k, 0)?.then_some("k cannot be negative"))
}

/// `_nP(n, k, replacement)` for `n` different items: the permutations of
/// `k` of them (`k = None`: of any length). None when SymPy's answer is
/// not an integer: `n**k` for a negative `k` with replacement (a Python
/// float), or `factorial(k)` for `k == n < 0` (`zoo`).
pub fn permutations_of_distinct(n: &BigInt, k: Option<i64>, replacement: bool) -> Option<BigInt> {
    let Some(k) = k else {
        let top = n.to_i64().unwrap_or(-1);
        return (0..=top)
            .map(|i| permutations_of_distinct(n, Some(i), replacement))
            .sum();
    };
    if k == 0 {
        return Some(BigInt::one());
    }
    if replacement {
        return (k > 0).then(|| num_traits::pow(n.clone(), k as usize));
    }
    let kb = BigInt::from(k);
    if kb > *n {
        return Some(BigInt::zero());
    }
    if kb == *n && k < 0 {
        // SymPy's factorial(k) branch: zoo, which the caller builds
        return None;
    }
    // prod(range(n - k + 1, n + 1)): k! when k == n, n when k == 1, and
    // 1 (an empty product) for k < 1
    let mut r = BigInt::one();
    let mut f = n - &kb + 1;
    while f <= *n {
        r *= &f;
        f += 1;
    }
    Some(r)
}

/// `_nP(histogram, k, replacement)` for a multiset with multiplicities
/// `mults`: the distinct permutations of `k` of its items. SymPy's
/// recursion removes one item at a time and is cached (`@cacheit`); the
/// count only depends on the multiplicities as a multiset, so the memo is
/// keyed on them sorted. None as for `permutations_of_distinct`.
pub fn permutations_of_multiset(
    mults: &[u64],
    k: Option<i64>,
    replacement: bool,
) -> Option<BigInt> {
    let mut key: Vec<u64> = mults.iter().copied().filter(|&m| m > 0).collect();
    let total: u64 = key.iter().sum();
    let Some(k) = k else {
        return (0..=total as i64)
            .map(|i| permutations_of_multiset(&key, Some(i), replacement))
            .sum();
    };
    if k == 0 {
        return Some(BigInt::one());
    }
    if replacement {
        return (k > 0).then(|| num_traits::pow(BigInt::from(key.len()), k as usize));
    }
    if k < 0 {
        // SymPy recurses until no items are left and sums nothing
        return Some(BigInt::zero());
    }
    key.sort_unstable();
    Some(multiset_np(&key, k as u64, &mut HashMap::new()))
}

fn multiset_np(m: &[u64], k: u64, memo: &mut HashMap<(Vec<u64>, u64), BigInt>) -> BigInt {
    let total: u64 = m.iter().sum();
    if k == 0 {
        return BigInt::one();
    }
    if k == total {
        let mut r = int_factorial(k);
        for &i in m.iter().filter(|&&i| i > 1) {
            r /= int_factorial(i);
        }
        return r;
    }
    if k > total {
        return BigInt::zero();
    }
    if k == 1 {
        return BigInt::from(m.len());
    }
    if let Some(v) = memo.get(&(m.to_vec(), k)) {
        return v.clone();
    }
    let mut tot = BigInt::zero();
    for i in 0..m.len() {
        let mut sub = m.to_vec();
        sub[i] -= 1;
        sub.retain(|&x| x > 0);
        sub.sort_unstable();
        tot += multiset_np(&sub, k - 1, memo);
    }
    memo.insert((m.to_vec(), k), tot.clone());
    tot
}

/// `_AOP_product(n)`: the coefficients of `prod(1 + x + ... + x**ni)`.
pub fn aop_product(ns: &[u64]) -> Vec<BigInt> {
    let mut rv = vec![BigInt::one()];
    for &ni in ns {
        let mut next = vec![BigInt::zero(); rv.len() + ni as usize];
        for (i, c) in rv.iter().enumerate() {
            for j in 0..=ni as usize {
                next[i + j] += c;
            }
        }
        rv = next;
    }
    rv
}

type Memo = HashMap<(Vec<u64>, Vec<u64>, Option<u64>), BigInt>;

/// The partitions of the multiset with multiplicities `mults` into
/// exactly `k` blocks, or into any number of blocks.
pub fn multiset_partitions(mults: &[u64], k: Option<u64>) -> BigInt {
    let total: u128 = mults.iter().map(|&m| u128::from(m)).sum();
    if total == 0 {
        return BigInt::from(u8::from(k.is_none_or(|k| k == 0)));
    }
    if let Some(k) = k {
        if k == 0 || u128::from(k) > total {
            return BigInt::zero();
        }
        if k == 1 || u128::from(k) == total {
            return BigInt::one();
        }
    }
    if mults.iter().all(|&m| m <= 1) {
        return k.map_or_else(
            || bell(total as u64),
            |k| seq::stirling2_row(total as u64).swap_remove(k as usize),
        );
    }
    if let Some(count) = dense_multiset_partitions(mults, k) {
        return count;
    }
    let mut memo = Memo::new();
    let rem: Vec<u64> = mults.to_vec();
    let max = rem.clone();
    count_parts(&rem, &max, k, &mut memo)
}

/// Coefficients of prod_(nonzero block b) (1 - z*x^b)^(-1), truncated
/// componentwise at mults. Each block type is a coin; ascending target
/// indices allow its reuse, without ordering the blocks or visiting them.
/// Dense work is bounded per call, not multiplied by a worker count.
fn dense_multiset_partitions(mults: &[u64], k: Option<u64>) -> Option<BigInt> {
    // Bound the table's storage; arbitrary-precision limbs stay exact.
    const MAX_TABLE_BYTES: usize = 1 << 20;
    const MAX_ADDITIONS: usize = 1_000_000;
    let columns = match k {
        Some(k) => usize::try_from(k).ok()?.checked_add(1)?,
        None => 1,
    };
    if columns.checked_mul(std::mem::size_of::<BigInt>())? > MAX_TABLE_BYTES {
        return None;
    }
    let mut counts = Vec::new();
    let mut strides = Vec::new();
    let (mut states, mut pairs) = (1usize, 1usize);
    for &count in mults.iter().filter(|&&m| m != 0) {
        let count = usize::try_from(count).ok()?;
        let radix = count.checked_add(1)?;
        strides.push(states);
        counts.push(count);
        states = states.checked_mul(radix)?;
        // Sum_(block=0..count) (count-block+1) per coordinate.
        let triangular = radix.checked_mul(radix.checked_add(1)?)? / 2;
        pairs = pairs.checked_mul(triangular)?;
        let table_bytes = states
            .checked_mul(columns)?
            .checked_mul(std::mem::size_of::<BigInt>())?;
        let additions = pairs.checked_sub(states)?.checked_mul(columns)?;
        if table_bytes > MAX_TABLE_BYTES || additions > MAX_ADDITIONS {
            return None;
        }
    }
    let mut coefficients = vec![BigInt::zero(); states.checked_mul(columns)?];
    coefficients[0] = BigInt::one();
    let mut block = vec![0usize; counts.len()];
    let mut target = block.clone();
    for block_index in 1..states {
        // Mixed-radix order: index = sum(digit[i] * stride[i]).
        for (digit, &upper) in block.iter_mut().zip(&counts) {
            if *digit < upper {
                *digit += 1;
                break;
            }
            *digit = 0;
        }
        target.copy_from_slice(&block);
        let mut index = block_index;
        loop {
            let parent = (index - block_index) * columns;
            let (earlier, row) = coefficients.split_at_mut(index * columns);
            if k.is_some() {
                for (value, source) in row[1..columns]
                    .iter_mut()
                    .zip(&earlier[parent..parent + columns - 1])
                {
                    *value += source;
                }
            } else {
                row[0] += &earlier[parent];
            }
            // Only visit targets >= block componentwise. They are in
            // ascending flat-index order, so every parent is already final
            // for this block type. No coordinate decoding or hash keys.
            let mut advanced = false;
            for (((digit, &lower), &upper), &stride) in
                target.iter_mut().zip(&block).zip(&counts).zip(&strides)
            {
                if *digit < upper {
                    *digit += 1;
                    index += stride;
                    advanced = true;
                    break;
                }
                index -= (*digit - lower) * stride;
                *digit = lower;
            }
            if !advanced {
                break;
            }
        }
    }
    coefficients.pop()
}

/// Multisets of nonzero parts (each at most `max` lexicographically)
/// summing to `rem`.
fn count_parts(rem: &[u64], max: &[u64], k: Option<u64>, memo: &mut Memo) -> BigInt {
    if rem.iter().all(|&r| r == 0) {
        return if k.is_none_or(|k| k == 0) {
            BigInt::one()
        } else {
            BigInt::zero()
        };
    }
    if k == Some(0) {
        return BigInt::zero();
    }
    if let Some(k) = k {
        let total: u128 = rem.iter().map(|&r| u128::from(r)).sum();
        if u128::from(k) > total {
            return BigInt::zero(); // Each remaining block must be nonempty.
        }
        if k == 1 {
            // The only possible block is rem itself, subject to the
            // lexicographic bound that avoids counting reordered blocks.
            return BigInt::from(u8::from(rem <= max));
        }
        if u128::from(k) == total {
            // Only singleton blocks remain. Their largest vector is the
            // unit vector of the first nonempty category.
            let mut largest = vec![0; rem.len()];
            largest[rem.iter().position(|&r| r != 0).expect("nonempty")] = 1;
            return BigInt::from(u8::from(largest.as_slice() <= max));
        }
    }
    let key = (rem.to_vec(), max.to_vec(), k);
    if let Some(v) = memo.get(&key) {
        return v.clone();
    }
    let mut total = BigInt::zero();
    let mut part = vec![0u64; rem.len()];
    loop {
        // the next part vector (an odometer over 0..=rem[i])
        let mut i = rem.len();
        loop {
            if i == 0 {
                memo.insert(key, total.clone());
                return total;
            }
            i -= 1;
            if part[i] < rem[i] {
                part[i] += 1;
                for p in part.iter_mut().skip(i + 1) {
                    *p = 0;
                }
                break;
            }
        }
        if part.as_slice() > max {
            continue;
        }
        let next: Vec<u64> = rem.iter().zip(&part).map(|(r, p)| r - p).collect();
        total += count_parts(&next, &part, k.map(|k| k - 1), memo);
    }
}

/// The derangements of a multiset with `counts[i] = (m, v)`: `v` items of
/// multiplicity `m`; `abs(integrate(exp(-x)*prod(laguerre(m, x)**v),
/// (x, 0, oo)))`.
pub fn derangements(counts: &[(u64, u64)]) -> BigInt {
    let mut poly = vec![BigRational::one()];
    for &(m, v) in counts {
        let lag = laguerre_coeffs(m);
        for _ in 0..v {
            poly = poly_mul(&poly, &lag);
        }
    }
    // integrate(x**k*exp(-x), (x, 0, oo)) = k!
    let mut s = BigRational::zero();
    for (k, c) in poly.iter().enumerate() {
        s += c * BigRational::from_integer(int_factorial(k as u64));
    }
    s.to_integer().abs()
}

/// `laguerre(n, x) = sum(binomial(n, k)*(-x)**k/k!)`.
fn laguerre_coeffs(n: u64) -> Vec<BigRational> {
    let mut out = Vec::with_capacity(n as usize + 1);
    let mut b = BigInt::one();
    for k in 0..=n {
        let mut c = BigRational::new(b.clone(), int_factorial(k));
        if k % 2 == 1 {
            c = -c;
        }
        out.push(c);
        b = b * BigInt::from(n - k) / BigInt::from(k + 1);
    }
    out
}

fn poly_mul(a: &[BigRational], b: &[BigRational]) -> Vec<BigRational> {
    let mut out = vec![BigRational::zero(); a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

/// The subfactorial `!n`.
pub fn subfactorial(n: u64) -> BigInt {
    let (mut a, mut b) = (BigInt::one(), BigInt::zero());
    if n == 0 {
        return a;
    }
    for i in 2..=n {
        let c = BigInt::from(i - 1) * (&a + &b);
        a = std::mem::replace(&mut b, c);
    }
    b
}

/// The Bell number `B_n`.
pub fn bell(n: u64) -> BigInt {
    seq::bell(n)
}

/// The partition number `p(n)`.
pub fn partition(n: u64) -> BigInt {
    seq::partition(n)
}

/// The Motzkin numbers `M_0 ..= M_n`.
pub fn motzkin_numbers(n: u64) -> Vec<BigInt> {
    seq::motzkin_numbers(n)
}

/// The Motzkin numbers `M_2, M_3, ...` while `keep(M_i)`, by the
/// recurrence `M_i = ((2i + 1) M_(i-1) + (3i - 3) M_(i-2)) / (i + 2)`.
fn motzkins_while(mut keep: impl FnMut(&BigInt) -> bool) {
    let (mut prev, mut m) = (BigInt::one(), BigInt::from(2));
    let mut i = 3u64;
    while keep(&m) {
        let next =
            (BigInt::from(2 * i + 1) * &m + BigInt::from(3 * i - 3) * &prev) / BigInt::from(i + 2);
        prev = std::mem::replace(&mut m, next);
        i += 1;
    }
}

/// `motzkin.is_motzkin(n)` for an integer `n`: whether it is a Motzkin
/// number.
pub fn is_motzkin(n: &BigInt) -> bool {
    if n.sign() != num_bigint::Sign::Plus {
        return false;
    }
    if *n <= BigInt::from(2) {
        return true;
    }
    let mut found = false;
    motzkins_while(|m| {
        found = m == n;
        m < n
    });
    found
}

/// `motzkin.find_motzkin_numbers_in_range(x, y)` for `0 <= x <= y`: the
/// Motzkin numbers in `[x, y]`, `1` once.
pub fn motzkin_numbers_in_range(x: &BigInt, y: &BigInt) -> Vec<BigInt> {
    let one = BigInt::one();
    let mut out = if x <= &one && &one <= y {
        vec![one]
    } else {
        vec![]
    };
    motzkins_while(|m| {
        if m > y {
            return false;
        }
        if m >= x {
            out.push(m.clone());
        }
        true
    });
    out
}

#[cfg(test)]
#[path = "count/partition_pruning_tests.rs"]
mod partition_pruning_tests;
