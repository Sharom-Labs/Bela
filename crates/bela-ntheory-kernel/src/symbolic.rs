//! The integer kernels of SymPy's number-theory `Function` classes that
//! `factor_.py` and `residue_ntheory.py` don't cover: `kronecker`
//! (`sympy.external.gmpy`), `udivisor_sigma` and the Carmichael numbers
//! (`is_carmichael`, `find_carmichael_numbers_in_range`,
//! `find_first_n_carmichaels`).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::{NResult, factorint, isprime, jacobi_symbol};

/// The Kronecker symbol `(a / n)` (gmpy's `kronecker`).
pub fn kronecker_symbol(a: &BigInt, n: &BigInt) -> i32 {
    if n.is_zero() {
        return i32::from(a.abs().is_one());
    }
    let mut sign = 1;
    let mut m = n.clone();
    if m.is_negative() {
        m = -m;
        if a.is_negative() {
            sign = -1;
        }
    }
    let mut twos = 0u64;
    while m.is_even() {
        m >>= 1;
        twos += 1;
    }
    if twos > 0 {
        if a.is_even() {
            return 0;
        }
        let r = a.mod_floor(&BigInt::from(8)).to_u32().unwrap_or(0);
        if (r == 3 || r == 5) && twos % 2 == 1 {
            sign = -sign;
        }
    }
    if m.is_one() {
        return sign;
    }
    sign * jacobi_symbol(a, &m).unwrap_or(0)
}

/// `udivisor_sigma(n, k)`: the sum of the `k`th powers of the unitary
/// divisors, `prod(1 + p**(e*k))`.
pub fn udivisor_sigma(n: &BigInt, k: u32) -> BigInt {
    factorint(n)
        .into_iter()
        .map(|(p, e)| BigInt::one() + num_traits::pow(p, (e * k) as usize))
        .product()
}

/// `is_carmichael(n)`.
pub fn is_carmichael(n: &BigInt) -> bool {
    if *n < BigInt::from(561) {
        return false;
    }
    n.is_odd()
        && !isprime(n)
        && factorint(n)
            .into_iter()
            .all(|(p, e)| e == 1 && ((n - 1u32) % (p - 1u32)).is_zero())
}

/// `find_carmichael_numbers_in_range(x, y)`.
pub fn find_carmichael_numbers_in_range(x: &BigInt, y: &BigInt) -> NResult<Vec<BigInt>> {
    if !(!x.is_negative() && x <= y) {
        return Err(
            "The provided range is not valid. x and y must be non-negative integers and x <= y"
                .into(),
        );
    }
    let mut i = if x.is_even() { x + 1u32 } else { x.clone() };
    let mut out = vec![];
    while i < *y {
        if is_carmichael(&i) {
            out.push(i.clone());
        }
        i += 2u32;
    }
    Ok(out)
}

/// `find_first_n_carmichaels(n)`.
pub fn find_first_n_carmichaels(n: usize) -> Vec<BigInt> {
    let mut out = vec![];
    let mut i = BigInt::from(561);
    while out.len() < n {
        if is_carmichael(&i) {
            out.push(i.clone());
        }
        i += 2u32;
    }
    out
}
