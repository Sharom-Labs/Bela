//! The pieces of mpmath's `MPContext` state that the special functions
//! read and change: the working precision `ctx.prec` (rounding is always
//! `round_nearest`), the exceptions they raise and catch, and the keyword
//! arguments threaded through `hyper`, `hypsum` and `hypercomb`.

use std::cell::Cell;

use crate::mpf::{MpError, Rnd};

/// mpmath's default rounding, `round_nearest`.
pub(crate) const RND: Rnd = Rnd::Nearest;

thread_local! {
    static PREC: Cell<i64> = const { Cell::new(53) };
}

/// This thread's working precision, unclamped (captured for a parallel
/// region).
pub fn thread_prec() -> i64 {
    PREC.with(|p| p.get())
}

/// Replace this thread's working precision, returning the old one.
pub fn replace_thread_prec(n: i64) -> i64 {
    PREC.with(|p| p.replace(n))
}

/// `ctx.prec`.
pub(crate) fn prec() -> i64 {
    PREC.with(|p| p.get())
}

/// `ctx.prec = n` (mpmath clamps to at least 1).
pub(crate) fn set_prec(n: i64) {
    PREC.with(|p| p.set(n.max(1)));
}

/// An error once the user stopped the computation, or its work is used up.
pub(crate) fn go_on() -> R<()> {
    if bela_par::work::stop_now() {
        return Err(Er::NoConv("work limit reached"));
    }
    Ok(())
}

/// `ctx.prec += n`.
pub(crate) fn add_prec(n: i64) {
    set_prec(prec() + n);
}

/// Restores `ctx.prec` when dropped: the `try: ... finally: ctx.prec =
/// orig` blocks of mpmath.
pub(crate) struct PrecGuard(i64);

impl PrecGuard {
    pub(crate) fn new() -> PrecGuard {
        PrecGuard(prec())
    }
    /// The precision saved on entry.
    pub(crate) fn orig(&self) -> i64 {
        self.0
    }
}

impl Drop for PrecGuard {
    fn drop(&mut self) {
        set_prec(self.0);
    }
}

/// The exceptions raised inside mpmath's special functions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Er {
    Mp(MpError),
    /// `NoConvergence`.
    NoConv(&'static str),
    /// `NotImplementedError`.
    NotImpl,
}

impl From<MpError> for Er {
    fn from(e: MpError) -> Er {
        Er::Mp(e)
    }
}

pub(crate) type R<T> = Result<T, Er>;

/// `ValueError(msg)`.
pub(crate) fn value_err<T>(msg: &'static str) -> R<T> {
    Err(Er::Mp(MpError::Value(msg)))
}

/// The keyword arguments of `hyper`, `hypsum` and `hypercomb` that the
/// special functions use.
#[derive(Clone, Debug, Default)]
pub(crate) struct Kw {
    pub maxterms: Option<i64>,
    pub maxprec: Option<i64>,
    pub force_series: bool,
    pub zeroprec: Option<i64>,
    pub infprec: Option<i64>,
    pub hmag: Option<i64>,
}

impl Kw {
    /// `force_series=True`.
    pub(crate) fn force() -> Kw {
        Kw {
            force_series: true,
            ..Kw::default()
        }
    }
}
