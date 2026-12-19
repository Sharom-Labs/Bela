//! Elementary functions: mpmath's `libelefun.py` (pure-Python backend),
//! ported function by function. Fixed-point helpers work on integers
//! scaled by `2**prec`; Python's floor semantics for `>>`, `//` and
//! `divmod` are kept throughout. mpmath's caches are mirrored, as their
//! contents (computed at fixed precision bands) decide the low bits.

mod constants;
pub use constants::{
    catalan_fixed, e_fixed, euler_fixed, ln_sqrt2pi_fixed, ln2_fixed, ln10_fixed, mpf_catalan,
    mpf_degree, mpf_e, mpf_euler, mpf_ln_sqrt2pi, mpf_ln2, mpf_ln10, mpf_phi, mpf_pi, mpf_sqrtpi,
    phi_fixed, pi_fixed, sqrtpi_fixed,
};
mod roots;
pub use roots::{mpf_cbrt, mpf_nthroot, mpf_pow};
mod logarithms;
pub(crate) use logarithms::{agm_fixed, log_agm, log_taylor_cached};
pub use logarithms::{log_int_fixed, mpf_log, mpf_log_hypot};
mod inverse;
pub use inverse::{mpf_acos, mpf_acosh, mpf_asin, mpf_asinh, mpf_atan, mpf_atan2, mpf_atanh};
mod exponential;
use exponential::cos_sin_basecase;
pub(crate) use exponential::exp_basecase;
#[cfg(test)]
use exponential::exponential_series;
pub use exponential::{mpf_cosh, mpf_cosh_sinh, mpf_exp, mpf_sinh, mpf_tanh};
mod trigonometry;
pub use trigonometry::{
    CosSin, CosSinOut, cos_sin_fixed, exp_fixed, mpf_cos, mpf_cos_pi, mpf_cos_sin,
    mpf_cos_sin_pair, mpf_cos_sin_pi, mpf_sin, mpf_sin_pi, mpf_tan,
};

mod fibonacci;
pub use fibonacci::mpf_fibonacci;

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::int::{Int, bitcount, giant_steps, isqrt_fast, lshift, rshift, shl, shr};
use crate::mpf::*;

const EXP_COSH_CUTOFF: i64 = 600;
const EXP_SERIES_U_CUTOFF: i64 = 1500;
const COS_SIN_CACHE_PREC: i64 = 400;
const COS_SIN_CACHE_STEP: i64 = 8;
pub(crate) const LOG_TAYLOR_PREC: i64 = 2500;
const LOG_TAYLOR_SHIFT: i64 = 9;
pub(crate) const LOG_AGM_MAG_PREC_RATIO: i64 = 20;
const ATAN_TAYLOR_PREC: i64 = 3000;
const ATAN_TAYLOR_SHIFT: i64 = 7;

type LogCache = HashMap<(Int, i64), (Int, Int)>;

/// mpmath's `constant_memo`: the value at the highest precision computed
/// so far, shifted down.
pub(crate) struct Memo {
    prec: i64,
    val: Int,
}

pub(crate) fn constant_memo(
    memo: &'static Mutex<Option<Memo>>,
    f: fn(i64) -> Int,
    prec: i64,
) -> Int {
    let mut m = memo.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mm) = m.as_ref() {
        if prec <= mm.prec {
            return shr(&mm.val, mm.prec - prec);
        }
    }
    let newprec = ((prec as f64) * 1.05 + 10.0) as i64;
    let val = f(newprec);
    let r = shr(&val, newprec - prec);
    *m = Some(Memo { prec: newprec, val });
    r
}

/// `def_mpf_constant(fixed)(prec, rnd)`.
pub(crate) fn mpf_constant(fixed: fn(i64) -> Int, prec: i64, rnd: Rnd) -> Mpf {
    let wp = prec + 20;
    let mut v = fixed(wp);
    if matches!(rnd, Rnd::Up | Rnd::Ceiling) {
        v += 1;
    }
    let bc = bitcount(&v);
    normalize(0, v, -wp, bc, prec, rnd)
}

fn int(v: i64) -> Int {
    Int::from(v)
}

fn to_f(x: &Int) -> f64 {
    x.to_f64().unwrap_or(f64::INFINITY)
}

/// Python's `int(f)`: truncation toward zero.
fn trunc_int(f: f64) -> Int {
    let t = f.trunc();
    if t.abs() < 9.0e15 {
        return Int::from(t as i64);
    }
    let bits = t.to_bits();
    let e = ((bits >> 52) & 0x7ff) as i64 - 1075;
    let m = Int::from((bits & ((1u64 << 52) - 1)) | (1u64 << 52));
    let v = if e >= 0 { shl(&m, e) } else { shr(&m, -e) };
    if t < 0.0 { -v } else { v }
}

fn floordiv(a: &Int, b: &Int) -> Int {
    a.div_floor(b)
}

/// `cache_prec_steps[prec]`.
fn cache_prec_step(prec: i64) -> i64 {
    static STEPS: OnceLock<Vec<i64>> = OnceLock::new();
    let steps = STEPS.get_or_init(|| {
        let mut v = vec![22, 22];
        let top = bitcount(&int(LOG_TAYLOR_PREC));
        for k in 1..=top {
            let val = (1i64 << k).min(LOG_TAYLOR_PREC) + 20;
            v.extend(std::iter::repeat_n(val, 1usize << (k - 1)));
        }
        v
    });
    steps[usize::try_from(prec).expect("cached precision fits usize")]
}

#[cfg(test)]
#[path = "elefun/exp_basecase_tests.rs"]
mod exp_basecase_tests;
