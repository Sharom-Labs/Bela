//! Integer helpers from mpmath's `libintmath.py`, with the pure-Python
//! backend's algorithms (`isqrt_fast` is approximate by design; its exact
//! results are part of mpmath's arithmetic and must be reproduced).

use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};

pub type Int = BigInt;

/// `bitcount(n)`: the bit length of `abs(n)`.
pub fn bitcount(n: &Int) -> i64 {
    n.bits() as i64
}

/// `trailing(n)`: the number of trailing zero bits of `abs(n)` (0 for 0).
pub fn trailing(n: &Int) -> i64 {
    n.trailing_zeros().map_or(0, |t| t as i64)
}

/// A number has this many bits before one operation on it takes long enough to
/// ask whether the user stopped the computation.
const LONG: i64 = 1 << 12;

/// Called for a number that is part of a long computation.
#[inline]
pub(crate) fn may_stop(bits: i64) {
    if bits > LONG {
        bela_par::work::leave_if_stopped();
    }
}

/// Python's `x >> n`, with unbounded shift counts and arithmetic rounding.
pub fn shr(x: &Int, n: impl Into<crate::exponent::Exponent>) -> Int {
    let n = n.into();
    debug_assert!(!n.is_negative());
    let bits = bitcount(x);
    may_stop(bits);
    if n > bits {
        return if x.is_negative() {
            -Int::one()
        } else {
            Int::zero()
        };
    }
    x >> n.to_i64().expect("bounded by integer bit count")
}

/// CPython 3.12/3.13's `MAX_LONG_DIGITS` (64-bit builds):
/// `(PY_SSIZE_T_MAX - offsetof(PyLongObject, ob_digit)) / sizeof(digit)`.
const MAX_LONG_DIGITS_312: i64 = (i64::MAX - 24) / 4;
/// CPython 3.14's `MAX_LONG_DIGITS`: `(INT64_MAX - 1) / PyLong_SHIFT`.
const MAX_LONG_DIGITS_314: i64 = (i64::MAX - 1) / 30;
/// The largest integer a shift makes: 1 GiB. An allocation that fails would end
/// the process, so the limit is far below what machines have.
const MAX_MATERIALIZED_SHIFT_BITS: i64 = 1_i64 << 33;

/// Materialize a left shift, distinguishing a Python shift-count overflow
/// from an allocation failure. Zero requires no allocation at any count.
pub fn try_shl(x: &Int, n: impl Into<crate::exponent::Exponent>) -> crate::mpf::MpResult<Int> {
    if x.is_zero() {
        return Ok(Int::zero());
    }
    let n = check_shl(x, n)?;
    Ok(x << n as usize)
}

/// Python's error for `x << n` (`n >= 0`) when the result is too large to
/// materialize; the shift count otherwise.
pub fn check_shl(x: &Int, n: impl Into<crate::exponent::Exponent>) -> crate::mpf::MpResult<i64> {
    use crate::mpf::MpError;
    let n = n.into();
    debug_assert!(!n.is_negative());
    if x.is_zero() {
        return Ok(n.to_i64().unwrap_or(0));
    }
    let bits = bitcount(x);
    // A shift within our materialization budget is far below either
    // CPython digit limit. Avoid building a BigInt just to check that case.
    if let Some(count) = n.to_i64()
        && (0..=MAX_MATERIALIZED_SHIFT_BITS).contains(&count)
        && bits <= MAX_MATERIALIZED_SHIFT_BITS - count
    {
        return Ok(count);
    }
    // `long_lshift1`'s result size in 30-bit digits decides between
    // `_PyLong_New`'s OverflowError and a failed allocation.
    let count = Int::from(n.clone());
    let partial = !(&count % 30_u32).is_zero();
    let digits = Int::from((bits + 29) / 30) + &count / 30_u32 + Int::from(u8::from(partial));
    if digits > Int::from(MAX_LONG_DIGITS_312) {
        return Err(MpError::Overflow);
    }
    if digits > Int::from(MAX_LONG_DIGITS_314) {
        return Err(MpError::ShiftOverflow);
    }
    let n = n.to_i64().ok_or(MpError::Overflow)?;
    if n > MAX_MATERIALIZED_SHIFT_BITS || bits > MAX_MATERIALIZED_SHIFT_BITS - n {
        return Err(MpError::Memory);
    }
    Ok(n)
}

/// Python's `x << n`; allocation errors reach the numeric boundary.
pub fn shl(x: &Int, n: impl Into<crate::exponent::Exponent>) -> Int {
    try_shl(x, n).unwrap_or_else(|e| {
        crate::mpf::defer(e);
        Int::zero()
    })
}

/// `rshift(x, n)`, allowing negative counts to mean left shifts.
pub fn rshift(x: &Int, n: impl Into<crate::exponent::Exponent>) -> Int {
    let n = n.into();
    if n >= 0 { shr(x, n) } else { shl(x, -n) }
}

/// `lshift(x, n)`, allowing negative counts to mean right shifts.
pub fn lshift(x: &Int, n: impl Into<crate::exponent::Exponent>) -> Int {
    let n = n.into();
    if n >= 0 { shl(x, n) } else { shr(x, -n) }
}

/// `-((-x) >> n)`: ceiling division by `2**n`.
pub fn shr_ceil(x: &Int, n: impl Into<crate::exponent::Exponent>) -> Int {
    -shr(&-x, n)
}

/// `giant_steps(start, target, n)`.
pub fn giant_steps(start: i64, target: i64, n: i64) -> Vec<i64> {
    let mut l = vec![target];
    while *l.last().unwrap() > start * n {
        let next = l.last().unwrap() / n + 2;
        l.push(next);
    }
    l.reverse();
    l
}

fn to_f64(x: &Int) -> f64 {
    x.to_f64().unwrap_or(f64::INFINITY)
}

/// Python's `int(f)` for a finite float (truncation toward zero).
fn int_of(f: f64) -> Int {
    let t = f.trunc();
    if t.abs() < 9.0e15 {
        Int::from(t as i64)
    } else {
        // Exact conversion of a large float.
        let bits = t.to_bits();
        let exp = ((bits >> 52) & 0x7ff) as i64 - 1075;
        let man = Int::from((bits & ((1u64 << 52) - 1)) | (1u64 << 52));
        let v = if exp >= 0 {
            man << usize::try_from(exp).expect("binary64 shift fits usize")
        } else {
            man >> usize::try_from(-exp).expect("binary64 shift fits usize")
        };
        if t < 0.0 { -v } else { v }
    }
}

/// `isqrt_small_python(x)`: exact floor square root by Newton division.
pub fn isqrt_small(x: &Int) -> Int {
    if x.is_zero() {
        return x.clone();
    }
    let one800 = Int::one() << 800usize;
    let one50 = Int::one() << 50usize;
    let mut r = if *x < one800 {
        if *x < one50 {
            return int_of(to_f64(x).powf(0.5));
        }
        int_of(to_f64(x).powf(0.5) * 1.00000000000001) + 1
    } else {
        let bc = bitcount(x);
        let n = bc / 2;
        let top = shr(x, 2 * n - 100);
        int_of(to_f64(&top).powf(0.5) + 2.0) << ((n - 50) as usize)
    };
    loop {
        let y = shr(&(&r + x / &r), 1);
        if y >= r {
            return r;
        }
        r = y;
    }
}

/// `isqrt_fast_python(x)`: approximate integer square root (almost always
/// floor(sqrt(x)), sometimes 1 ulp low), exactly as mpmath computes it.
pub fn isqrt_fast(x: &Int) -> Int {
    // `x < 2**k` compared by bit length (a negative x is below them all),
    // without materializing the powers.
    let bits = if x.is_negative() { 0 } else { x.bits() };
    if bits <= 800 {
        let mut y = int_of(to_f64(x).powf(0.5));
        if bits > 100 {
            y = shr(&(&y + x / &y), 1);
            if bits > 200 {
                y = shr(&(&y + x / &y), 1);
                if bits > 400 {
                    y = shr(&(&y + x / &y), 1);
                }
            }
        }
        return y;
    }
    let mut bc = bitcount(x);
    let guard_bits = 10;
    let x = shl(x, 2 * guard_bits);
    bc += 2 * guard_bits;
    bc += bc & 1;
    let hbc = bc / 2;
    let startprec = 50.min(hbc);
    let top = shr(&x, bc - 2 * startprec);
    let mut r = int_of(
        2f64.powi(i32::try_from(2 * startprec).expect("initial root precision fits i32"))
            * to_f64(&top).powf(-0.5),
    );
    let mut pp = startprec;
    let mut p = startprec;
    for step in giant_steps(startprec, hbc, 2) {
        p = step;
        let r2 = shr(&(&r * &r), 2 * pp - p);
        let xr2 = shr(&(shr(&x, bc - p) * r2), p);
        r = shr(&(&r * ((Int::from(3) << (p as usize)) - xr2)), pp + 1);
        pp = p;
    }
    shr(&(r * shr(&x, hbc)), p + guard_bits)
}

/// `sqrtrem_python(x)`: exact `(floor(sqrt(x)), x - floor(sqrt(x))**2)`.
pub fn sqrtrem(x: &Int) -> (Int, Int) {
    let y = isqrt(x);
    let rem = x - &y * &y;
    (y, rem)
}

/// `isqrt(x)`: exact floor square root.
pub fn isqrt(x: &Int) -> Int {
    // num-bigint starts from `to_f64`, which past 2**1024 overflows: the
    // root is still right, but the floating-point overflow flag is raised,
    // which NumPy reports as a warning. Start from the root of the top bits.
    let bits = x.bits();
    if bits <= 1000 || x.is_negative() {
        return x.sqrt();
    }
    let k = usize::try_from(bits / 4).expect("root shift fits usize");
    // Above sqrt(x), since x < ((x >> 2k) + 1) * 4**k <= (s + 1)**2 * 4**k.
    let mut y = (isqrt(&(x >> (2 * k))) + 1u32) << k;
    loop {
        let next = (&y + x / &y) >> 1usize;
        if next >= y {
            return y;
        }
        y = next;
    }
}

/// `sqrt_fixed(x, prec)`.
pub fn sqrt_fixed(x: &Int, prec: i64) -> Int {
    isqrt_fast(&shl(x, prec))
}

/// `numeral(n, base=10)`: the decimal digits of `n`.
pub fn numeral(n: &Int) -> String {
    n.to_str_radix(10)
}

/// `ifac(n)`: `n!`.
pub fn ifac(n: u64) -> Int {
    (1..=n).fold(Int::one(), |acc, k| acc * k)
}

/// `abs(x)` as an owned integer.
pub fn iabs(x: &Int) -> Int {
    x.abs()
}

/// `ifac2(n)`: the double factorial `n!!`.
pub fn ifac2(n: u64) -> Int {
    let mut p = Int::one();
    let mut k = if n & 1 == 1 { 1 } else { 2 };
    while k <= n {
        p *= k;
        k += 2;
    }
    p
}

/// `list_primes(n)`: the primes `<= n`, by the sieve of Eratosthenes.
pub fn list_primes(n: u64) -> Vec<u64> {
    let n = n as usize + 1;
    let mut sieve: Vec<bool> = vec![true; n.max(2)];
    sieve[0] = false;
    sieve[1] = false;
    let mut i = 2;
    while i * i < n {
        if sieve[i] {
            let mut j = i * i;
            while j < n {
                sieve[j] = false;
                j += i;
            }
        }
        i += 1;
    }
    (0..n).filter(|&k| sieve[k]).map(|k| k as u64).collect()
}

/// `ifib(n)`: the `n`-th Fibonacci number (`n >= 0`).
pub fn ifib(n: u64) -> Int {
    ifib_unless(n, || false).expect("never stopped")
}

/// [`ifib`], asking `stop` before each step: `None` once it returns true.
pub fn ifib_unless(mut n: u64, stop: impl Fn() -> bool) -> Option<Int> {
    // mpmath.libintmath.ifib: Dijkstra's logarithmic algorithm. Walking
    // every preceding Fibonacci number makes large exact indices quadratic
    // in their output size, even though only one value was requested.
    let (mut a, mut b, mut p, mut q) = (Int::one(), Int::zero(), Int::zero(), Int::one());
    while n != 0 {
        if stop() {
            return None;
        }
        if n & 1 != 0 {
            let aq = &a * &q;
            let next_a = &b * &q + &aq + &a * &p;
            b = &b * &p + aq;
            a = next_a;
            n -= 1;
        } else {
            let qq = &q * &q;
            let next_p = &p * &p + &qq;
            q = qq + ((&p * &q) << 1);
            p = next_p;
            n >>= 1;
        }
    }
    Some(b)
}

#[cfg(test)]
#[path = "int/shift_tests.rs"]
mod shift_tests;

#[cfg(test)]
#[path = "int/fibonacci_tests.rs"]
mod fibonacci_tests;

#[cfg(test)]
#[path = "int/sqrt_tests.rs"]
mod sqrt_tests;
