//! The exact integer and rational sequences behind the number functions,
//! and the coefficients of their polynomial sequences (constant term
//! first).
//!
//! Each gives SymPy's values (from `sympy/functions/combinatorial/
//! numbers.py`, `sympy/polys/appellseqs.py` and `mpmath`'s exact Euler
//! numbers); the algorithms are the textbook recurrences.
//!
//! Those that return an `Option` give `None` once the computation is stopped.

use std::cell::RefCell;

use bela_par::work::{stop, stop_now};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

use super::gamma::bernoulli_poly_coeffs;

/// The Fibonacci number `F_n` for `n >= 0`.
pub fn fibonacci(n: u64) -> BigInt {
    bela_mp::int::ifib(n)
}

/// [`fibonacci`], which can be stopped.
pub fn fibonacci_checked(n: u64) -> Option<BigInt> {
    bela_mp::int::ifib_unless(n, stop_now)
}

/// The Tribonacci number `T_n` (`T_0 = 0`, `T_1 = T_2 = 1`).
pub fn tribonacci(n: u64) -> Option<BigInt> {
    let (mut a, mut b, mut c) = (BigInt::zero(), BigInt::one(), BigInt::one());
    for _ in 0..n {
        if stop() {
            return None;
        }
        let d = &a + &b + &c;
        a = std::mem::replace(&mut b, std::mem::replace(&mut c, d));
    }
    Some(a)
}

/// The coefficients of the Fibonacci polynomial `F_n(x)` for `n >= 1`
/// (`F_1 = 1`, `F_2 = x`, `F_n = x*F_(n-1) + F_(n-2)`).
pub fn fibonacci_poly(n: u64) -> Option<Vec<BigInt>> {
    let mut prev: Vec<BigInt> = vec![BigInt::zero()];
    let mut cur: Vec<BigInt> = vec![BigInt::one()];
    for _ in 1..n {
        if stop_now() {
            return None;
        }
        // x*cur + prev
        let mut next = vec![BigInt::zero(); cur.len() + 1];
        for (k, c) in cur.iter().enumerate() {
            next[k + 1] += c;
        }
        for (k, c) in prev.iter().enumerate() {
            next[k] += c;
        }
        prev = std::mem::replace(&mut cur, next);
    }
    Some(cur)
}

/// The coefficients of the Tribonacci polynomial `T_n(x)` (`T_0 = 0`,
/// `T_1 = 1`, `T_2 = x**2`, `T_n = x**2*T_(n-1) + x*T_(n-2) + T_(n-3)`).
pub fn tribonacci_poly(n: u64) -> Option<Vec<BigInt>> {
    let mut t: [Vec<BigInt>; 3] = [
        vec![],
        vec![BigInt::one()],
        vec![BigInt::zero(), BigInt::zero(), BigInt::one()],
    ];
    if n < 3 {
        return Some(t[n as usize].clone());
    }
    for _ in 3..=n {
        if stop_now() {
            return None;
        }
        let len = (t[2].len() + 2).max(t[1].len() + 1).max(t[0].len());
        let mut next = vec![BigInt::zero(); len];
        for (k, c) in t[2].iter().enumerate() {
            next[k + 2] += c;
        }
        for (k, c) in t[1].iter().enumerate() {
            next[k + 1] += c;
        }
        for (k, c) in t[0].iter().enumerate() {
            next[k] += c;
        }
        let [a, b, c] = t;
        let _ = a;
        t = [b, c, next];
    }
    Some(t[2].clone())
}

/// The Stirling numbers of the second kind `S(n, 0..=n)`.
pub fn stirling2_row(n: u64) -> Vec<BigInt> {
    let n = n as usize;
    let mut row = vec![BigInt::zero(); n + 1];
    row[0] = BigInt::one();
    for i in 1..=n {
        for j in (1..=i).rev() {
            row[j] = BigInt::from(j) * &row[j] + &row[j - 1];
        }
        row[0] = BigInt::zero();
    }
    row
}

/// The Stirling numbers of the first kind (unsigned) `c(n, 0..=n)`.
pub fn stirling1_row(n: u64) -> Vec<BigInt> {
    let n = n as usize;
    let mut row = vec![BigInt::zero(); n + 1];
    row[0] = BigInt::one();
    for i in 1..=n {
        for j in (1..=i).rev() {
            row[j] = BigInt::from(i - 1) * &row[j] + &row[j - 1];
        }
        row[0] = BigInt::zero();
    }
    row
}

/// The Bell number `B_n`.
pub fn bell(n: u64) -> BigInt {
    stirling2_row(n).into_iter().sum()
}

/// The Motzkin numbers `M_0 ..= M_n`.
pub fn motzkin_numbers(n: u64) -> Vec<BigInt> {
    let mut m = vec![BigInt::one(), BigInt::one()];
    for i in 2..=n {
        let i = i as usize;
        let v = (BigInt::from(2 * i + 1) * &m[i - 1] + BigInt::from(3 * i - 3) * &m[i - 2])
            / BigInt::from(i + 2);
        m.push(v);
    }
    m.truncate(n as usize + 1);
    m
}

/// The zigzag (Andre) number `A_n`, by the Seidel-Entringer boustrophedon.
pub fn andre_number(n: u64) -> Option<BigInt> {
    let mut row = vec![BigInt::one()];
    for k in 1..=n as usize {
        let mut next = vec![BigInt::zero(); k + 1];
        for j in 1..=k {
            if stop() {
                return None;
            }
            next[j] = &next[j - 1] + &row[k - j];
        }
        row = next;
    }
    row.pop()
}

/// The Euler number `E_n` (zero for odd `n`).
pub fn euler_number(n: u64) -> Option<BigInt> {
    if n % 2 == 1 {
        return Some(BigInt::zero());
    }
    let a = andre_number(n)?;
    Some(if n % 4 == 0 { a } else { -a })
}

thread_local! {
    static PARTITIONS: RefCell<Vec<BigInt>> = RefCell::new(vec![BigInt::one()]);
}

/// The number of partitions `p(n)`, by Euler's pentagonal recurrence.
pub fn partition(n: u64) -> BigInt {
    partition_unless(n, || false).expect("never stopped")
}

/// [`partition`], which can be stopped.
pub fn partition_checked(n: u64) -> Option<BigInt> {
    partition_unless(n, stop)
}

fn partition_unless(n: u64, stop: impl Fn() -> bool) -> Option<BigInt> {
    let n = n as usize;
    // Taken out meanwhile: `stop` can run the host's code, which may come here.
    let mut p = PARTITIONS.with(|table| table.replace(vec![BigInt::one()]));
    let value = extend_partitions(&mut p, n, stop).then(|| p[n].clone());
    PARTITIONS.with(|table| *table.borrow_mut() = p);
    value
}

/// Continue the table `p` to `n`; false if it was stopped.
fn extend_partitions(p: &mut Vec<BigInt>, n: usize, stop: impl Fn() -> bool) -> bool {
    while p.len() <= n {
        let m = p.len();
        let mut s = BigInt::zero();
        for k in 1.. {
            let g1 = k * (3 * k - 1) / 2;
            if g1 > m {
                break;
            }
            if stop() {
                return false;
            }
            let sign_pos = k % 2 == 1;
            let mut term = p[m - g1].clone();
            let g2 = k * (3 * k + 1) / 2;
            if g2 <= m {
                term += &p[m - g2];
            }
            if sign_pos {
                s += term;
            } else {
                s -= term;
            }
        }
        p.push(s);
    }
    true
}

/// Partitions of n with largest part <= max_part, when at most one part
/// can exceed the bound. Reuse the existing Euler table; subtract precisely
/// the disjoint classes with oversized part j, each counted by p(n-j).
/// None requests the general bounded-part DP instead.
pub fn partition_bounded(n: u64, max_part: u64) -> Option<BigInt> {
    if u128::from(n) >= 2 * (u128::from(max_part) + 1) {
        return None;
    }
    let mut count = partition(n);
    if max_part < n {
        PARTITIONS.with(|cache| {
            let cache = cache.borrow();
            for coefficient in &cache[..(n - max_part) as usize] {
                count -= coefficient;
            }
        });
    }
    Some(count)
}

/// The coefficients of the Euler polynomial `E_n(x)`:
/// `2/(n + 1)*(B_(n+1)(x) - 2**(n+1)*B_(n+1)(x/2))`.
pub fn euler_poly(n: u64) -> Vec<BigRational> {
    let m = n as usize + 1;
    let b = bernoulli_poly_coeffs(m);
    let two = BigRational::from_integer(BigInt::from(2));
    let scale = &two / BigRational::from_integer(BigInt::from(m));
    let mut out: Vec<BigRational> = b
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let p = num_traits::pow(BigInt::from(2), m - k);
            c * BigRational::from_integer(BigInt::one() - p) * &scale
        })
        .collect();
    while out.len() > 1 && out.last().is_some_and(Zero::is_zero) {
        out.pop();
    }
    out
}

/// The coefficients of the Genocchi polynomial `G_n(x) = -n*E_(n-1)(x)`
/// (`G_0 = 0`).
pub fn genocchi_poly(n: u64) -> Vec<BigRational> {
    if n == 0 {
        return vec![BigRational::zero()];
    }
    let f = BigRational::from_integer(-BigInt::from(n));
    euler_poly(n - 1).into_iter().map(|c| c * &f).collect()
}

/// The Bernoulli number `B_n` (SymPy's `B_1 = 1/2`).
pub fn bernoulli_number(n: u64) -> BigRational {
    if n == 1 {
        return BigRational::new(BigInt::one(), BigInt::from(2));
    }
    if n % 2 == 1 {
        return BigRational::zero();
    }
    let (p, q) = bela_mp::gammazeta::bernfrac(n as i64);
    BigRational::new(p, q)
}

/// `(1 - 2**m) / 4**m` for an integer `m` (`andre.eval`'s factor).
pub fn andre_factor(m: i64) -> BigRational {
    let pow2 = |e: i64| {
        let p =
            BigRational::from_integer(num_traits::pow(BigInt::from(2), e.unsigned_abs() as usize));
        if e >= 0 { p } else { p.recip() }
    };
    (BigRational::one() - pow2(m)) / pow2(2 * m)
}
