//! The kernel boundary of numerical expression evaluation. `bela-evalf`
//! owns the recursive engine; scalar conversions, precision types and the
//! pending error channel stay available without an installed engine.

use crate::build::num::Coeff;
use crate::expr::{Context, Expr, Node, Special};
use crate::number::Number;
use bela_mp::context::MpNum;
use bela_mp::elefun as ef;
use bela_mp::int::Int;
use bela_mp::mpf::{self as mp, Mpf, Rnd};
use std::sync::OnceLock;

const FAST: Rnd = Rnd::Down;

mod evalf_ceiling;
#[doc(hidden)]
pub use super::num_foreign::as_mpf_val as foreign_mpf;
#[doc(hidden)]
pub use evalf_ceiling::past_precision_ceiling;
pub use evalf_ceiling::with_precision_ceiling;
pub mod numeric_bridge;
pub mod numeric_errors;
#[doc(hidden)]
pub mod quadratic_peak;
pub mod strip_end;

/// Errors `evalf` raises.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalfError {
    /// SymPy's `PrecisionExhausted` (with `strict=True`).
    PrecisionExhausted(String),
    /// A `ValueError`, e.g. "got complex zero with unknown accuracy".
    Value(String),
    /// A `TypeError`, e.g. comparing a symbolic term in `evalf_sum`.
    Type(String),
    /// A `NotImplementedError` for an evaluation bela can't do yet.
    Unsupported(String),
    /// A value SymPy computes (through mpmath) that bela can't yet.
    NotImplemented(String),
}

thread_local! {
    /// A value `_eval_evalf` would compute but bela can't (see
    /// [`evalf_unsupported`]); `evalf` reports it.
    static UNSUPPORTED: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

/// The slot of [`evalf_unsupported`] (emptied after a panic).
#[doc(hidden)]
#[inline]
pub fn unsupported_slot() -> &'static std::thread::LocalKey<std::cell::RefCell<Option<String>>> {
    &UNSUPPORTED
}

/// Record that `_eval_evalf` has a value bela doesn't compute, so `evalf`
/// raises `NotImplementedError` instead of leaving the node unevaluated.
#[doc(hidden)]
pub fn evalf_unsupported(what: String) {
    UNSUPPORTED.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_none() {
            *c = Some(what);
        }
    });
}

/// `chop` of `evalf`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Chop {
    Off,
    /// `chop=True`.
    On,
    /// `chop=tolerance`.
    Tol(f64),
}

/// The options of `Expr.evalf`.
#[derive(Clone, Debug)]
pub struct EvalfOptions {
    pub maxn: i64,
    pub chop: Chop,
    pub strict: bool,
    /// `subs={...}`, values already sympified.
    pub subs: Option<Vec<(Expr, Expr)>>,
    /// `quad='osc'`: integrals by oscillatory quadrature (`quadosc`).
    pub quad_osc: bool,
}

impl Default for EvalfOptions {
    fn default() -> Self {
        EvalfOptions {
            maxn: 100,
            chop: Chop::Off,
            strict: false,
            subs: None,
            quad_osc: false,
        }
    }
}

/// A part's accuracy is SymPy's only when the part is there, except for
/// zero (`(None, None, prec, None)`).
#[derive(Clone, Debug, PartialEq)]
pub struct EvalfParts {
    pub re: Option<Mpf>,
    pub im: Option<Mpf>,
    pub re_acc: Option<i64>,
    pub im_acc: Option<i64>,
}

/// The result of SymPy's `evalf(x, prec, options)`.
#[derive(Clone, Debug, PartialEq)]
pub enum EvalfQuad {
    Parts(EvalfParts),
    /// `S.ComplexInfinity`
    Zoo,
}

/// The `options` dict of SymPy's internal `evalf`.
#[derive(Clone, Debug, Default)]
pub struct EvalfDictOptions {
    pub maxprec: Option<i64>,
    pub chop: Option<Chop>,
    pub strict: bool,
    pub subs: Option<Vec<(Expr, Expr)>>,
    pub quad_osc: bool,
}

/// mpmath's `prec_to_dps` and `dps_to_prec`.
pub fn prec_to_dps(n: i64) -> i64 {
    mp::prec_to_dps(n)
}

pub fn dps_to_prec(n: i64) -> i64 {
    mp::dps_to_prec(n)
}

/// `mpf_norm(from_man_exp(fixed(prec + 10), -prec - 10), prec)`, as the
/// `_as_mpf_val` of `EulerGamma`, `Catalan` and `GoldenRatio`.
fn fixed_constant(fixed: fn(i64) -> Int, prec: i64) -> Mpf {
    let rv = mp::from_man_exp(fixed(prec + 10), -prec - 10, 0, FAST);
    Number::Float(crate::Float::from_mpf(rv, prec).expect("finite")).to_mpf(prec)
}

fn coeff_prec(c: &Coeff) -> i64 {
    c.as_number().map_or(-1, Number::prec)
}

/// Dominant-component flag and accuracy loss of the smaller component.
/// Exponents stay exact here; only the evaluator's internal storage clamps.
#[inline]
pub fn relative_accuracy_loss(
    re: &bela_mp::exponent::Exponent,
    im: &bela_mp::exponent::Exponent,
) -> (bool, bela_mp::exponent::Exponent) {
    if re > im {
        (true, im - re)
    } else {
        (false, re - im)
    }
}

/// Absolute-size decision for a raw component; special values are excluded
/// by the caller, since their tuple sizes are not numerical magnitudes.
pub fn chop_absolute_size(
    size: &bela_mp::exponent::Exponent,
    prec: &bela_mp::exponent::Exponent,
) -> bool {
    size < &(4 - prec)
}

/// Relative-size decision, using the original real-minus-imaginary size.
pub fn chop_relative_size(
    delta: &bela_mp::exponent::Exponent,
    accuracy: &bela_mp::exponent::Exponent,
    prec: &bela_mp::exponent::Exponent,
    imaginary: bool,
) -> bool {
    accuracy < &bela_mp::exponent::Exponent::from(2)
        && if imaginary {
            delta - accuracy >= prec - 4
        } else {
            delta - accuracy <= 4 - prec
        }
}

impl Context {
    /// `Float._new(mpf, prec, zero)`: with `zero`, a zero value is the
    /// integer 0; NaN and the infinities are the singletons.
    #[inline]
    pub fn float_mpf(&self, mpf: Mpf, prec: i64, zero: bool) -> Expr {
        if !zero && mpf == Mpf::zero() {
            return self.number(Number::Float(Number::zero().to_float(prec)));
        }
        Coeff::from_mpf(mpf, prec).expr(self)
    }

    /// `e._as_mpf_val(prec)` for numbers and the constants (`None` when
    /// `e` has no such method).
    #[inline]
    pub fn as_mpf_val(&self, e: &Expr, prec: i64) -> Option<Mpf> {
        match self.to_mpmath_atom(e, prec)? {
            MpNum::R(m) => Some(m),
            MpNum::C(_) => None,
        }
    }

    /// `e._eval_evalf(prec)`.
    pub fn eval_evalf_at(&self, e: &Expr, prec: i64) -> Option<Expr> {
        self.eval_evalf(e, prec)
    }

    /// `Function._should_evalf(arg)`: the precision to evaluate a function
    /// of `arg` at, or -1.
    pub(crate) fn should_evalf(&self, arg: &Expr) -> i64 {
        match arg.node() {
            Node::Number(Number::Float(f)) => f.prec(),
            Node::Add(_) => match self.pure_complex(arg) {
                Some((a, b)) => coeff_prec(&a).max(coeff_prec(&b)),
                None => -1,
            },
            _ => -1,
        }
    }

    /// `xe.as_real_imag()` for a numeric `xe` built from numbers and `I`.
    #[doc(hidden)]
    pub fn numeric_real_imag(&self, xe: &Expr) -> Option<(Expr, Expr)> {
        if matches!(
            xe.node(),
            Node::Special(Special::NaN | Special::ComplexInfinity)
        ) {
            return Some((self.nan(), self.nan()));
        }
        if let Some(c) = Coeff::of(xe).filter(Coeff::is_number_class) {
            return Some((c.expr(self), self.zero()));
        }
        let (a, b) = self.pure_complex(xe)?;
        Some((a.expr(self), b.expr(self)))
    }

    /// `_to_mpmath` outside Function's conversion-error catch block.
    pub fn to_mpmath_checked(&self, x: &Expr, prec: i64, allow_ints: bool) -> Option<MpNum> {
        self.to_mpmath(x, prec, allow_ints).or_else(|| {
            crate::build::defer_error(crate::Error::InvalidArgument(
                "cannot convert to mpmath number".into(),
            ));
            None
        })
    }

    /// `make_mpf(x._as_mpf_val(prec))` for the classes with `_as_mpf_val`,
    /// and `I` (which evaluates to `mpc(0, 1)`).
    #[doc(hidden)]
    #[inline]
    pub fn to_mpmath_atom(&self, x: &Expr, prec: i64) -> Option<MpNum> {
        match x.node() {
            Node::Number(n) => Some(MpNum::R(n.to_mpf(prec))),
            Node::Special(s) => Some(MpNum::R(match s {
                Special::Pi => ef::mpf_pi(prec, FAST),
                Special::E => ef::mpf_e(prec, FAST),
                Special::Infinity => Mpf::inf(),
                Special::NegativeInfinity => Mpf::ninf(),
                Special::NaN => Mpf::nan(),
                Special::ImaginaryUnit => return Some(MpNum::C((Mpf::zero(), Mpf::one()))),
                Special::ComplexInfinity | Special::True | Special::False => return None,
                Special::EulerGamma => fixed_constant(ef::euler_fixed, prec),
                Special::Catalan => fixed_constant(ef::catalan_fixed, prec),
                Special::GoldenRatio => fixed_constant(ef::phi_fixed, prec),
                Special::TribonacciConstant => {
                    let Some(Number::Float(f)) = self.tribonacci_evalf(prec)?.as_number().cloned()
                    else {
                        return None;
                    };
                    Number::Float(f).to_mpf(prec)
                }
            })),
            _ => None,
        }
    }

    /// `TribonacciConstant._eval_evalf(prec)`: its closed form, evaluated
    /// with four extra bits.
    #[doc(hidden)]
    pub fn tribonacci_evalf(&self, prec: i64) -> Option<Expr> {
        let s33 = self.pow_(&self.int(33), &self.half());
        let third = self.rat(crate::Integer::ONE, crate::Integer::Small(3));
        let t = self.mul_(vec![self.int(3), s33]);
        let a = self.pow_(&self.sub_(&self.int(19), &t), &third);
        let b = self.pow_(&self.add_(vec![self.int(19), t]), &third);
        let e = self.mul_(vec![self.add_(vec![self.one(), a, b]), third]);
        let rv = self.eval_evalf(&e, prec + 4)?;
        let n = rv.as_number()?;
        Some(self.number(Number::Float(n.to_float(prec))))
    }

    /// `Expr._from_mpmath(v, prec)`.
    #[inline]
    pub fn mpmath_expr(&self, v: MpNum, prec: i64) -> Expr {
        match v {
            MpNum::R(m) => Coeff::from_mpf(m, prec).expr(self),
            MpNum::C((re, im)) => {
                let re = Coeff::from_mpf(re, prec).expr(self);
                let im = Coeff::from_mpf(im, prec).expr(self);
                let im = self.mul_(vec![im, self.imaginary_unit()]);
                self.add_(vec![re, im])
            }
        }
    }

    /// Normalize a raw mpf, preserving infinity/NaN sentinel tuples.
    /// Float construction and the public `mpf_norm` share this rounding rule.
    pub fn normalize_mpf(&self, value: Mpf, prec: i64) -> Mpf {
        if value.man == 0.into() && value.bc != 0 {
            return value;
        }
        crate::bela_mp::mpf::normalize(
            value.sign,
            value.man,
            value.exp,
            value.bc,
            prec,
            crate::bela_mp::mpf::Rnd::Nearest,
        )
    }

    /// The numbers `(re, im)` of a sum `re + im*I` (`Add._mpc_`), or None.
    pub fn as_real_imag_parts_of_pure(
        &self,
        e: &Expr,
    ) -> Option<(crate::number::Number, crate::number::Number)> {
        let (h, c) = self.pure_complex(e)?;
        Some((h.as_number()?.clone(), c.as_number()?.clone()))
    }

    /// `Function._eval_evalf`: the mpmath function, with the arguments
    /// converted at five extra bits. A value that went past the range of
    /// an `Mpf` on the way (`airyai(2**64 + 1)` underflowing to 0) is no
    /// value; result exponents are unbounded.
    /// Function._eval_evalf catches ValueError while converting arguments,
    /// but not errors from the subsequent mpmath function call.
    pub fn function_mpmath_args(&self, xs: &[Expr], prec: i64) -> Option<Vec<MpNum>> {
        let previous = crate::build::take_deferred_error();
        let args = xs.iter().map(|x| self.to_mpmath(x, prec, true)).collect();
        let failure = crate::build::take_deferred_error();
        let failed = failure.is_some();
        if let Some(error) = previous {
            crate::build::defer_error(error);
        }
        if let Some(error) = failure {
            if !matches!(error, crate::Error::InvalidArgument(_)) {
                crate::build::defer_error(error);
            }
        }
        if failed { None } else { args }
    }

    /// The complete direct operation for atoms. The outer option separates
    /// a known lack of a result from a request that needs the evaluator.
    #[doc(hidden)]
    #[inline]
    pub fn direct_numeric_atom(&self, x: &Expr, prec: i64) -> Option<Option<Expr>> {
        Some(match x.node() {
            Node::Number(n) => Some(Coeff::from_mpf(n.to_mpf(prec), prec).expr(self)),
            Node::Special(v) => match v {
                Special::Pi => Some(Coeff::from_mpf(ef::mpf_pi(prec, FAST), prec).expr(self)),
                Special::E => Some(Coeff::from_mpf(ef::mpf_e(prec, FAST), prec).expr(self)),
                Special::EulerGamma | Special::Catalan | Special::GoldenRatio => self
                    .as_mpf_val(x, prec)
                    .map(|m| Coeff::from_mpf(m, prec).expr(self)),
                Special::TribonacciConstant => return None,
                Special::ComplexInfinity => None,
                _ => Some(x.clone()),
            },
            _ => return None,
        })
    }
    pub fn evalf(&self, e: &Expr, n: i64, options: &EvalfOptions) -> Result<Expr, EvalfError> {
        let mut out = None;
        if let Some(service) = service() {
            service(self, EvalfRequest::Evalf(e, n, options, &mut out));
        }
        out.unwrap_or_else(|| Err(missing_error()))
    }

    pub fn evalf_complex(&self, e: &Expr, prec: i64) -> Option<(Mpf, Mpf)> {
        let mut out = None;
        if let Some(service) = service() {
            service(self, EvalfRequest::Complex(e, prec, &mut out));
        }
        out.unwrap_or_else(missing)
    }

    pub fn evalf_complex_bounded(&self, e: &Expr, bits: i64) -> Option<(Mpf, Mpf)> {
        let mut out = None;
        if let Some(service) = service() {
            service(self, EvalfRequest::Bounded(e, bits, &mut out));
        }
        out.unwrap_or_else(missing)
    }

    pub fn eval_evalf(&self, e: &Expr, prec: i64) -> Option<Expr> {
        if crate::build::deferred_error_pending() {
            return None;
        }
        if let Some(v) = self.direct_numeric_atom(e, prec) {
            return v;
        }
        let mut out = None;
        if let Some(service) = service() {
            service(self, EvalfRequest::Direct(e, prec, &mut out));
        }
        out.unwrap_or_else(missing)
    }

    pub fn to_mpmath(&self, e: &Expr, prec: i64, allow_ints: bool) -> Option<MpNum> {
        if allow_ints && let Node::Number(Number::Integer(i)) = e.node() {
            return Some(MpNum::R(mp::from_int(i.to_big(), 0, FAST)));
        }
        if let Some(v) = self.to_mpmath_atom(e, prec) {
            return Some(v);
        }
        let mut out = None;
        if let Some(service) = service() {
            service(self, EvalfRequest::Mpmath(e, prec, allow_ints, &mut out));
        }
        out.unwrap_or_else(missing)
    }

    pub fn evalf_parts(
        &self,
        e: &Expr,
        prec: i64,
        options: &EvalfDictOptions,
    ) -> Result<EvalfQuad, EvalfError> {
        let mut out = None;
        if let Some(service) = service() {
            service(self, EvalfRequest::Parts(e, prec, options, &mut out));
        }
        out.unwrap_or_else(|| Err(missing_error()))
    }

    pub fn get_integer_part_parts(
        &self,
        e: &Expr,
        no: i64,
        options: &EvalfDictOptions,
    ) -> Result<EvalfParts, EvalfError> {
        let mut out = None;
        if let Some(service) = service() {
            service(self, EvalfRequest::IntegerParts(e, no, options, &mut out));
        }
        out.unwrap_or_else(|| Err(missing_error()))
    }

    pub(crate) fn integer_part_ints(
        &self,
        e: &Expr,
        no: i64,
    ) -> Result<Option<(Int, Int)>, EvalfError> {
        let mut out = None;
        if let Some(service) = service() {
            service(self, EvalfRequest::IntegerInts(e, no, &mut out));
        }
        out.unwrap_or_else(|| Err(missing_error()))
    }
}

// One registered entry point for whole evaluations; scalar conversions do
// not use it. Typed output slots avoid transporting the largest result in
// every request and avoid constructing an error on the installed path.
#[doc(hidden)]
#[allow(clippy::type_complexity)]
pub enum EvalfRequest<'a> {
    Evalf(
        &'a Expr,
        i64,
        &'a EvalfOptions,
        &'a mut Option<Result<Expr, EvalfError>>,
    ),
    Complex(&'a Expr, i64, &'a mut Option<Option<(Mpf, Mpf)>>),
    Bounded(&'a Expr, i64, &'a mut Option<Option<(Mpf, Mpf)>>),
    Direct(&'a Expr, i64, &'a mut Option<Option<Expr>>),
    Mpmath(&'a Expr, i64, bool, &'a mut Option<Option<MpNum>>),
    Parts(
        &'a Expr,
        i64,
        &'a EvalfDictOptions,
        &'a mut Option<Result<EvalfQuad, EvalfError>>,
    ),
    IntegerParts(
        &'a Expr,
        i64,
        &'a EvalfDictOptions,
        &'a mut Option<Result<EvalfParts, EvalfError>>,
    ),
    IntegerInts(
        &'a Expr,
        i64,
        &'a mut Option<Result<Option<(Int, Int)>, EvalfError>>,
    ),
}

type Service = fn(&Context, EvalfRequest<'_>);
static SERVICE: OnceLock<Service> = OnceLock::new();

#[cfg(any(test, feature = "test-owners"))]
#[path = "../../../../bela-evalf/src/evaluate/mod.rs"]
#[allow(dead_code)] // The shared provider includes its external test probe.
mod fixture;

#[inline]
fn service() -> Option<&'static Service> {
    #[cfg(any(test, feature = "test-owners"))]
    if SERVICE.get().is_none() && crate::test_owners::enabled() {
        let _ = SERVICE.get_or_init(|| fixture::service);
    }
    SERVICE.get()
}

#[doc(hidden)]
pub fn install(service: Service) {
    let _ = SERVICE.set(service);
}

#[cold]
fn missing<T>() -> Option<T> {
    crate::ext::required::unavailable("bela-evalf", "numeric expression evaluation")
}

#[cold]
fn missing_error() -> EvalfError {
    let error = crate::ext::required::missing("bela-evalf", "numeric expression evaluation");
    EvalfError::Unsupported(error.to_string())
}
