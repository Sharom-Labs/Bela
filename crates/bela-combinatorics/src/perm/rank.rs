//! Ranking and successors: lexicographic, Myrvold-Ruskey (`nonlex`) and
//! Trotter-Johnson orders, and inversion vectors.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

use super::Af;
use crate::{Error, Result};

pub fn factorial(n: usize) -> BigInt {
    (1..=n).fold(BigInt::one(), |acc, k| acc * k)
}

/// The largest `k` whose `k!` mpmath's `ifac` memo holds (`150` once
/// mpmath is imported; it grows to at most `MAX_FACTORIAL_CACHE = 1000`).
static IFAC_MEMO_TOP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(150);

/// mpmath's pure-Python `ifac(n)` (SymPy's `ZZ.factorial` with Python
/// ground types): `n!`, memoizing up to `1000!`; a negative `n` finds no
/// memo entry, skips the loop and gives the largest memoized factorial.
pub fn mpmath_ifac(n: Option<usize>) -> BigInt {
    use std::sync::atomic::Ordering;
    match n {
        None => factorial(IFAC_MEMO_TOP.load(Ordering::Relaxed)),
        Some(n) => {
            IFAC_MEMO_TOP.fetch_max(n.min(1000), Ordering::Relaxed);
            factorial(n)
        }
    }
}

/// `rank()`: the lexicographic rank.
pub fn rank_lex(a: &[usize]) -> BigInt {
    let mut rho = a.to_vec();
    let size = a.len();
    if size == 0 {
        return BigInt::zero();
    }
    let mut n = size - 1;
    let mut psize = factorial(n);
    let mut rank = BigInt::zero();
    for j in 0..size - 1 {
        rank += &psize * rho[j];
        for i in j + 1..size {
            if rho[i] > rho[j] {
                rho[i] -= 1;
            }
        }
        psize /= n;
        n -= 1;
    }
    rank
}

/// `unrank_lex(size, rank)`.
pub fn unrank_lex(size: usize, rank: &BigInt) -> Af {
    let mut perm = vec![0usize; size];
    let mut rank = rank.clone();
    let mut psize = BigInt::one();
    for i in 0..size {
        let new_psize = &psize * (i + 1);
        let d = rank.mod_floor(&new_psize).div_floor(&psize);
        rank -= &d * &psize;
        let d = d.to_usize().unwrap_or(0);
        perm[size - i - 1] = d;
        for x in perm.iter_mut().skip(size - i) {
            if *x + 1 > d {
                *x += 1;
            }
        }
        psize = new_psize;
    }
    perm
}

/// `next_lex()`.
pub fn next_lex(a: &[usize]) -> Option<Af> {
    let mut perm = a.to_vec();
    let n = perm.len();
    if n < 2 {
        // SymPy indexes `perm[-1]` (an IndexError when empty).
        return None;
    }
    let mut i = n as isize - 2;
    while i >= 0 && perm[i as usize + 1] < perm[i as usize] {
        i -= 1;
    }
    if i < 0 {
        return None;
    }
    let mut i = i as usize;
    let mut j = n - 1;
    while perm[j] < perm[i] {
        j -= 1;
    }
    perm.swap(i, j);
    i += 1;
    j = n - 1;
    while i < j {
        perm.swap(i, j);
        i += 1;
        j -= 1;
    }
    Some(perm)
}

/// `unrank_nonlex(n, r)`.
pub fn unrank_nonlex(n: usize, r: &BigInt) -> Af {
    let mut a: Af = (0..n).collect();
    let mut r = r.mod_floor(&factorial(n));
    let mut m = n;
    while m > 0 {
        let (q, rem) = r.div_mod_floor(&BigInt::from(m));
        a.swap(m - 1, rem.to_usize().unwrap());
        r = q;
        m -= 1;
    }
    a
}

/// `rank_nonlex(inv_perm)`.
pub fn rank_nonlex(a: &[usize], inv: Option<&[usize]>) -> BigInt {
    let mut inv = match inv {
        Some(i) => i.to_vec(),
        None => super::invert(a),
    };
    if inv.is_empty() {
        return BigInt::zero();
    }
    let mut perm = a.to_vec();
    // s_n + n*(s_{n-1} + (n-1)*(...)), computed innermost first.
    let mut terms = Vec::new();
    let mut n = perm.len();
    while n > 1 {
        let s = perm[n - 1];
        let t = inv[n - 1];
        perm.swap(n - 1, t);
        inv[n - 1] = inv[s];
        inv[s] = t;
        terms.push((s, n));
        n -= 1;
    }
    let mut r = BigInt::zero();
    for (s, n) in terms.into_iter().rev() {
        r = BigInt::from(s) + BigInt::from(n) * r;
    }
    r
}

/// `next_nonlex()`.
pub fn next_nonlex(a: &[usize]) -> Option<Af> {
    let r = rank_nonlex(a, None);
    if r == factorial(a.len()) - 1 {
        return None;
    }
    Some(unrank_nonlex(a.len(), &(r + 1)))
}

/// `rank_trotterjohnson()`.
pub fn rank_trotterjohnson(a: &[usize]) -> BigInt {
    if a.is_empty() || super::is_identity(a) {
        return BigInt::zero();
    }
    if a == [1, 0] {
        return BigInt::one();
    }
    let n = a.len();
    let mut rank = BigInt::zero();
    for j in 1..n {
        let mut k = 1usize;
        let mut i = 0;
        while a[i] != j {
            if a[i] < j {
                k += 1;
            }
            i += 1;
        }
        let j1 = j + 1;
        if rank.is_even() {
            rank = &rank * j1 + j1 - k;
        } else {
            rank = &rank * j1 + k - 1;
        }
    }
    rank
}

/// `unrank_trotterjohnson(size, rank)`.
pub fn unrank_trotterjohnson(size: usize, rank: &BigInt) -> Af {
    unrank_trotterjohnson_checked(size, rank).expect("a rank below size!")
}

/// [`unrank_trotterjohnson`] for any rank, with Python's list indexing:
/// a rank past `size! - 1` reads negative indices from the end, and
/// `None` is SymPy's `IndexError` (`list index out of range`).
pub fn unrank_trotterjohnson_checked(size: usize, rank: &BigInt) -> Option<Af> {
    let len = size as i64;
    let at = |i: i64| -> Option<usize> {
        let j = if i < 0 { i + len } else { i };
        (0..len).contains(&j).then_some(j as usize)
    };
    let mut perm = vec![0usize; size];
    let mut r2 = BigInt::zero();
    let n = factorial(size);
    let mut pj = BigInt::one();
    for j in 2..=size {
        pj *= j;
        let r1 = (rank * &pj).div_floor(&n);
        // An index this far out of range fails on the first assignment.
        let k = (&r1 - &r2 * j).to_i64().unwrap_or(i64::MAX / 4);
        let ji = j as i64;
        if r2.is_even() {
            let mut i = ji - 1;
            while i > ji - k - 1 {
                perm[at(i)?] = perm[at(i - 1)?];
                i -= 1;
            }
            perm[at(ji - k - 1)?] = j - 1;
        } else {
            let mut i = ji - 1;
            while i > k {
                perm[at(i)?] = perm[at(i - 1)?];
                i -= 1;
            }
            perm[at(k)?] = j - 1;
        }
        r2 = r1;
    }
    Some(perm)
}

/// `next_trotterjohnson()`.
pub fn next_trotterjohnson(a: &[usize]) -> Option<Af> {
    let mut pi = a.to_vec();
    let n = pi.len();
    let mut st = 0;
    let mut rho = pi.clone();
    let mut done = false;
    let mut m = n as isize - 1;
    while m > 0 && !done {
        let mu = m as usize;
        let d = rho.iter().position(|&x| x == mu).unwrap();
        for i in d..mu {
            rho[i] = rho[i + 1];
        }
        let par = super::parity(&rho[..mu]);
        if par == 1 {
            if d == mu {
                m -= 1;
            } else {
                pi.swap(st + d, st + d + 1);
                done = true;
            }
        } else if d == 0 {
            m -= 1;
            st += 1;
        } else {
            pi.swap(st + d, st + d - 1);
            done = true;
        }
    }
    if m == 0 {
        return None;
    }
    Some(pi)
}

/// `inversion_vector()`.
pub fn inversion_vector(a: &[usize]) -> Vec<usize> {
    let n = a.len();
    (0..n.saturating_sub(1))
        .map(|i| (i + 1..n).filter(|&j| a[j] < a[i]).count())
        .collect()
}

/// `from_inversion_vector(inversion)`.
pub fn from_inversion_vector(inv: &[i64]) -> Result<Af> {
    let size = inv.len();
    let mut rest: Vec<usize> = (0..=size).collect();
    let mut perm = Vec::with_capacity(size + 1);
    for &k in inv {
        // Python indexing: negative indices count from the end.
        let idx = if k < 0 { rest.len() as i64 + k } else { k };
        if idx < 0 || idx as usize >= rest.len() {
            return Err(Error::value("The inversion vector is not valid."));
        }
        perm.push(rest.remove(idx as usize));
    }
    perm.extend(rest);
    Ok(perm)
}

/// `inversions()`: the number of inversions.
pub fn inversions(a: &[usize]) -> usize {
    let n = a.len();
    let mut count = 0;
    for i in 0..n.saturating_sub(1) {
        count += a[i + 1..].iter().filter(|&&c| a[i] > c).count();
    }
    count
}
