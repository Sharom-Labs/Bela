//! Number theory on integers, ported from SymPy's `ntheory`: primality,
//! prime generation, factorization, divisor functions, residues, modular
//! arithmetic and the other submodules of `sympy.ntheory`.
//!
//! Functions take and return `BigInt`. Arguments are assumed already
//! validated (SymPy's `as_int` checks live in the Python layer); functions
//! whose SymPy counterparts raise `ValueError` return `Err` with SymPy's
//! message.

use num_bigint::{BigInt, Sign};
use num_integer::Integer as _;
use num_traits::{Signed as _, Zero as _};

pub type NResult<T> = Result<T, String>;

pub mod combinatorial;
pub mod continued_fraction;
mod crypto;
pub mod ecm;
pub mod egyptian;
pub mod elliptic;
pub mod factor;
pub mod generate;
pub mod modular;
pub mod multinomial;
pub mod partitions;
pub mod primetest;
pub mod qs;
pub mod rational;
pub mod residue;
pub mod rng;
mod symbolic;
pub mod util;

pub use crypto::{
    bifid_decipher, bifid_encipher, hill, lfsr_connection_polynomial, lfsr_sequence,
    railfence_order, vigenere,
};
pub use factor::{
    divisor_count, divisor_sigma, divisors, factorint, factorint_u64, mobius, multiplicity,
    primefactors, primenu, primeomega, reduced_totient, reduced_totient_from_factors, totient,
    totient_from_factors,
};
pub use generate::{nextprime, nextprime_ith, prevprime, prime, primepi, primerange, sieve};
pub use modular::{crt, invert, matrix_inv_mod};
pub use primetest::{isprime, isprime_u64};
pub use residue::{is_primitive_root, jacobi_symbol, legendre_symbol, n_order, primitive_root};
pub use symbolic::{
    find_carmichael_numbers_in_range, find_first_n_carmichaels, is_carmichael, kronecker_symbol,
    udivisor_sigma,
};

/// `integer_nthroot(y, n)`: `(floor(y**(1/n)), exact)` for `y >= 0`.
pub fn integer_nthroot(y: &BigInt, n: u32) -> (BigInt, bool) {
    util::iroot(y, n)
}

/// `perfect_power(n)` (`big=True`): `(b, e)` with `b**e == n`, `e > 1` as
/// large as possible, or `None`. Negative `n` take odd exponents only.
pub fn perfect_power(n: &BigInt) -> Option<(BigInt, u32)> {
    if n.is_negative() {
        let (b, e) = factor::perfect_power_max(&-n, 2)?;
        let e2 = e & e.wrapping_neg();
        let b = num_traits::pow(b, e2 as usize);
        let e = e / e2;
        return if e > 1 { Some((-b, e as u32)) } else { None };
    }
    factor::perfect_power_max(n, 2).map(|(b, e)| (b, e as u32))
}

/// `digits(n, b)`: `[b] + digits of abs(n)` with a minus sign on the base
/// for negative `n`, as SymPy's `digits` (`[-b, ...]`).
pub fn digits(n: &BigInt, b: &BigInt) -> Vec<BigInt> {
    let mut y = n.abs();
    let mut ds = vec![];
    if y.is_zero() {
        ds.push(BigInt::zero());
    }
    while !y.is_zero() {
        let (q, r) = y.div_rem(b);
        ds.push(r);
        y = q;
    }
    ds.push(if n.sign() == Sign::Minus {
        -b
    } else {
        b.clone()
    });
    ds.reverse();
    ds
}

#[cfg(test)]
mod tests;
