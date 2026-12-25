//! Gamma-related functions: the Bernoulli number, polygamma, gamma and
//! integer zeta sections of mpmath's `libmp/gammazeta.py` (pure-Python
//! backend), ported function by function.
//!
//! mpmath's caches are mirrored, with the same keys and the same reuse
//! rules: several of them (the Bernoulli numbers at a working precision,
//! the gamma Taylor coefficients, integer zeta values) hand back values
//! computed at another precision, so results depend on the call history
//! exactly as mpmath's do. Locks are never held across a call that can
//! re-enter the same cache.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock};

use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::elefun::*;
use crate::int::{Int, bitcount, ifac, ifac2, list_primes, lshift, rshift, shl, shr};
use crate::mpc::*;
use crate::mpf::*;

const MAX_BERNOULLI_CACHE: i64 = 3000;
const MAX_GAMMA_TAYLOR_PREC: i64 = 5000;
const GAMMA_STIRLING_BETA: f64 = 0.2;
const SMALL_FACTORIAL_CACHE_SIZE: i64 = 150;

const POLE: MpError = MpError::Value("gamma function pole");
const PSI_POLE: MpError = MpError::Value("polygamma pole");

fn int(v: impl Into<Int>) -> Int {
    v.into()
}

fn lock<T>(m: &'static OnceLock<Mutex<T>>, init: fn() -> T) -> MutexGuard<'static, T> {
    let m = m.get_or_init(|| Mutex::new(init()));
    m.lock().unwrap_or_else(|poisoned| {
        // Left in the middle of an update, by a stopped computation.
        let mut cache = poisoned.into_inner();
        *cache = init();
        m.clear_poison();
        cache
    })
}

/// Python's `a // b`.
fn fdiv(a: &Int, b: &Int) -> Int {
    a.div_floor(b)
}

/// The signed mantissa of `x`.
fn sman(x: &Mpf) -> Int {
    if x.sign == 1 {
        -x.man.clone()
    } else {
        x.man.clone()
    }
}

/// `math.log(n, 2)` for a positive integer (Python divides natural logs).
fn log2_py(n: &Int) -> f64 {
    n.to_f64().unwrap_or(f64::INFINITY).ln() / 2f64.ln()
}

fn i64_of(n: &Int) -> i64 {
    n.to_i64().expect("integer out of range")
}

/// `small_factorial_cache[n]`: `n!` as an mpf.
fn small_factorial(n: i64) -> Mpf {
    from_int(ifac(n as u64), 0, ROUND_FAST)
}

// ---------------------------------------------------------------------------
mod bernoulli;
mod complex_gamma;
mod gamma_variants;
mod integer_zeta;
mod polygamma;
mod real_gamma;
mod stirling;
mod taylor;
mod zeta;

pub use bernoulli::{bernfrac, mpf_bernoulli};
pub use complex_gamma::{mpc_gamma, mpc_gamma_type};
pub use gamma_variants::{
    mpc_factorial, mpc_loggamma, mpc_rgamma, mpf_factorial, mpf_gamma_int, mpf_loggamma, mpf_rgamma,
};
pub use integer_zeta::mpf_zeta_int;
pub use polygamma::{mpc_harmonic, mpc_psi, mpc_psi0, mpf_harmonic, mpf_psi, mpf_psi0};
pub use real_gamma::{mpf_gamma, mpf_gamma_type};
pub use zeta::{ZetaValues, mpf_zeta};

use integer_zeta::borwein_coefficients;
use stirling::complex_stirling_series;
use stirling::real_stirling_series;
use taylor::gamma_fixed_taylor;
#[cfg(test)]
use taylor::{gamma_small_taylor, gamma_taylor_coefficients};

#[cfg(test)]
#[path = "gammazeta/taylor_shortcut_tests.rs"]
mod taylor_shortcut_tests;

#[cfg(test)]
#[path = "gammazeta/shift_failure_tests.rs"]
mod shift_failure_tests;

#[cfg(test)]
#[path = "gammazeta/polygamma_reflection_tests.rs"]
mod polygamma_reflection_tests;
