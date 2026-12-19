//! Raw mpmath-compatible arithmetic with arbitrary-size binary exponents.
//!
//! Legacy infallible arithmetic entry points retain the first allocation error
//! until the enclosing numeric operation reports it. Fallible entry points
//! return errors directly. Callers of infallible arithmetic must drain the
//! error slot before accepting their result.
use crate::int::Int;
use crate::wide_mpf as wide;

/// A rounding mode (mpmath's `round_nearest`, `round_floor`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rnd {
    /// To nearest, ties to even.
    Nearest,
    Floor,
    Ceiling,
    /// Away from zero.
    Up,
    /// Toward zero (mpmath's `round_fast`).
    Down,
}

/// mpmath's `round_fast`, the default of most libmp functions.
pub const ROUND_FAST: Rnd = Rnd::Down;

/// Arithmetic that mpmath reports with exceptions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MpError {
    /// An upstream local variable is read before being initialized.
    UnboundLocal(&'static str),
    /// An adaptive numerical algorithm did not converge.
    NoConvergence(&'static str),
    /// A Python numeric operation is not defined for the operand types.
    Type(&'static str),
    ZeroDivision,
    /// Integer/fixed-point division with an explicit Python diagnostic.
    ZeroDivisionMessage(&'static str),
    Memory,
    Overflow,
    /// A left shift whose result has more digits than CPython 3.14 allows
    /// (`OverflowError: too many digits in integer`) but not more than
    /// 3.12/3.13 allow, which try to allocate it (`MemoryError`).
    ShiftOverflow,
    /// Overflow from a conversion with a distinct Python diagnostic.
    OverflowMessage(&'static str),
    /// The real result is undefined, e.g. the square root of a negative
    /// number (mpmath's `ComplexResult`).
    ComplexResult,
    /// An argument outside the function's domain (mpmath's `ValueError`).
    Value(&'static str),
}

pub type MpResult<T> = Result<T, MpError>;

pub use wide::{
    Mpf, dps_to_prec, frexp, from_decimal_parts, from_float, from_int, from_man_exp, from_rational,
    from_str, ldexp, mpf_abs, mpf_ceil, mpf_cmp, mpf_div, mpf_eq, mpf_floor, mpf_frexp, mpf_ge,
    mpf_gt, mpf_hypot, mpf_le, mpf_lt, mpf_mod, mpf_mul, mpf_mul_int, mpf_neg, mpf_nint, mpf_pos,
    mpf_pow_int, mpf_rdiv_int, mpf_round_int, mpf_shift, mpf_sign, mpf_sqrt, negative_rnd,
    normalize, normalize1, prec_to_dps, repr_dps, round_int, to_digits_exp, to_float, to_int,
    to_rational, to_str,
};

thread_local! {
    static ARITHMETIC_ERROR: std::cell::RefCell<Option<MpError>> = const { std::cell::RefCell::new(None) };
}

#[inline]
pub fn arithmetic_error_pending() -> bool {
    ARITHMETIC_ERROR.with(|e| e.borrow().is_some())
}
thread_local! {
    /// Set whenever an error is recorded in a deferred-error slot (this
    /// crate's arithmetic slot or the engine's), and cleared by a full drain
    /// (`bela_core::take_pending_error`): while it is clear every slot is
    /// empty, so a result boundary checks one thread-local instead of all.
    static ERROR_MAYBE_PENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Note that a deferred-error slot was filled (see `ERROR_MAYBE_PENDING`).
#[inline]
pub fn note_error_pending() {
    ERROR_MAYBE_PENDING.with(|f| f.set(true));
}

/// Whether a deferred-error slot may be filled (false: all are empty).
#[inline]
pub fn error_maybe_pending() -> bool {
    ERROR_MAYBE_PENDING.with(std::cell::Cell::get)
}

/// After draining every deferred-error slot.
#[inline]
pub fn clear_error_maybe_pending() {
    ERROR_MAYBE_PENDING.with(|f| f.set(false));
}

pub fn take_arithmetic_error() -> Option<MpError> {
    ARITHMETIC_ERROR.with(|e| e.borrow_mut().take())
}
pub(crate) fn defer(error: MpError) {
    note_error_pending();
    ARITHMETIC_ERROR.with(|e| {
        e.borrow_mut().get_or_insert(error);
    });
}
/// Preserve the first arithmetic failure from a legacy infallible entry point.
/// Its caller must drain [`take_arithmetic_error`] before accepting a result.
pub fn finish(value: MpResult<Mpf>) -> Mpf {
    value.unwrap_or_else(|e| {
        defer(e);
        Mpf::nan()
    })
}
pub fn mpf_add(s: &Mpf, t: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    finish(wide::mpf_add(s, t, prec, rnd))
}
pub fn mpf_sub(s: &Mpf, t: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    finish(wide::mpf_sub(s, t, prec, rnd))
}
pub fn mpf_sum(xs: &[Mpf], prec: i64, rnd: Rnd, absolute: bool) -> Mpf {
    finish(wide::mpf_sum(xs, prec, rnd, absolute))
}
pub fn mpf_frac(s: &Mpf, prec: i64, rnd: Rnd) -> Mpf {
    finish(wide::mpf_frac(s, prec, rnd))
}
pub fn mpf_perturb(s: &Mpf, sign: u8, prec: i64, rnd: Rnd) -> Mpf {
    finish(wide::mpf_perturb(s, sign, prec, rnd))
}
pub fn to_fixed(s: &Mpf, prec: i64) -> Int {
    wide::to_fixed(s, prec).unwrap_or_else(|e| {
        defer(e);
        Int::from(0)
    })
}

/// Convert a requested working precision, never a stored exponent.
pub fn precision(n: &crate::exponent::Exponent) -> MpResult<i64> {
    // mpmath's fixed-point arithmetic at such a precision fails shifting a
    // small mantissa by about `n` bits: Python's error for `1 << n`.
    let Some(n) = n.to_i64() else {
        return Err(
            match crate::int::check_shl(&crate::int::Int::from(1), n.clone()) {
                Err(MpError::ShiftOverflow) => MpError::ShiftOverflow,
                _ => MpError::Overflow,
            },
        );
    };
    if n > (1 << 31) {
        return Err(MpError::Memory);
    }
    Ok(n)
}

#[cfg(test)]
#[path = "mpf/error_tests.rs"]
mod error_tests;
