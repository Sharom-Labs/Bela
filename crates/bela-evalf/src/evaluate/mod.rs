//! Numerical evaluation at any precision: SymPy's `evalf`.
//!
//! Ported from SymPy 1.14 (`sympy/core/evalf.py`, and the `_eval_evalf`
//! methods of `Number`, `NumberSymbol`, `AssocOp`, `Mul`, `Pow` and
//! `Function`), with mpmath's functions from `bela-mp`, so values agree
//! with SymPy's to the last bit. Generic integral, sum, product and
//! `Piecewise` orchestration stays here; class-specific special numeric
//! payloads are registered by `bela-special`. `get_integer_part` (for
//! `floor` and `ceiling`) proves zero only when its expansion is zero.
//!
//! An intermediate result is SymPy's quadruple `(re, im, re_acc, im_acc)`:
//! `None` parts are exact zeros, and the accuracies are the estimated
//! relative accuracies in bits.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

mod argument_sides;
mod arithmetic;
mod complex_parts;
mod conversions;
mod cut_side;
mod direct_evaluation;
mod elementary;
mod function_accuracy;
mod function_slopes;
mod integer_parts;
mod later_terms;
mod peak_integral;
mod precision;
mod reciprocal_reality;
mod summation;
mod unit_modulus;
use precision::{
    accuracy_bound, carried_accuracy, chop_parts, complex_accuracy, evalf_workprec, fastlog,
    finalize_complex, is_inf_nan, precision_exhausted, unknown_above,
};

mod mpmath;
use mpmath::MpNum;

use bela_mp::elefun as ef;
use bela_mp::int::{Int, bitcount};
use bela_mp::mpc::{self as mc, Mpc};
use bela_mp::mpf::{self as mp, Mpf, Rnd};
use num_traits::{Signed, Zero};

use bela_core as kernel;
use kernel::build::evalf as evalf_ceiling;
use kernel::build::evalf::{
    Chop, EvalfDictOptions, EvalfError, EvalfOptions, EvalfParts, EvalfQuad, EvalfRequest,
    chop_absolute_size, chop_relative_size, dps_to_prec, evalf_unsupported, relative_accuracy_loss,
    unsupported_slot,
};
use kernel::build::num::Coeff;
use std::ops::Deref;

// Carry the same single context pointer in recursive calls as the kernel
// implementation did; a borrowed wrapper would add a pointer load.
#[derive(Clone, Copy)]
struct Evaluator<'a>(&'a Context);

impl Deref for Evaluator<'_> {
    type Target = Context;
    #[inline]
    fn deref(&self) -> &Context {
        self.0
    }
}

use kernel::assume::{facts, is_number};
use kernel::expr::{Context, Expr, Func, Node, Special};
use kernel::number::{Integer, Number};
use kernel::order::sympy_args;

/// Python's `float('inf')` and `-inf`, as SymPy uses them for accuracies.
const INF: i64 = 1 << 60;
const MINUS_INF: i64 = -(1 << 60);
/// About 100 digits.
const DEFAULT_MAXPREC: i64 = 333;
/// `round_nearest`, SymPy's rounding.
const RND: Rnd = Rnd::Nearest;

#[path = "evalf_codegen.rs"]
mod codegen_mp;
/// mpmath's default `round_fast`, used where SymPy passes no rounding.
const FAST: Rnd = Rnd::Down;
/// `math.log2(10)`.
const LG10: f64 = std::f64::consts::LOG2_10;
/// `chop` asks for at most so many more bits to tell a part from zero: beside
/// `exp(10**9)` a sum that cancels stays a part without digits.
const MOST_MISSING_BITS: i64 = 10_000;
// Bits requested beyond the precision of the returned Float components.
const OUTPUT_GUARD_BITS: i64 = 4;

/// `(re, im, re_acc, im_acc)`; an accuracy is meaningless when its part is
/// `None`.
#[derive(Clone, Debug)]
pub(crate) struct Quad {
    re: Option<Mpf>,
    im: Option<Mpf>,
    re_acc: i64,
    im_acc: i64,
}

#[derive(Clone, Debug)]
pub(crate) enum Res {
    Val(Quad),
    /// `S.ComplexInfinity`.
    Zoo,
}

fn val(re: Option<Mpf>, im: Option<Mpf>, re_acc: i64, im_acc: i64) -> Res {
    Res::Val(Quad {
        re,
        im,
        re_acc,
        im_acc,
    })
}

fn real(re: Mpf, acc: i64) -> Res {
    val(Some(re), None, acc, 0)
}

fn imag(im: Mpf, acc: i64) -> Res {
    val(None, Some(im), 0, acc)
}

fn zero() -> Res {
    val(None, None, 0, 0)
}

#[derive(Debug)]
enum Fail {
    /// SymPy's `NotImplementedError`: fall back to `_eval_evalf`.
    NotImpl,
    /// An unresolved divisor left no bound on a reciprocal's magnitude.
    /// This must not take the direct evalf fallback, which has no error bound.
    MagnitudeUnknown,
    Err(EvalfError),
}

impl From<EvalfError> for Fail {
    fn from(e: EvalfError) -> Fail {
        Fail::Err(e)
    }
}

/// A numerical backend failure is not an unimplemented evaluation.
fn numeric_failure(error: bela_mp::MpError) -> Fail {
    kernel::build::defer_error(error.into());
    Fail::NotImpl
}

type R = Result<Res, Fail>;

/// `re, im, re_acc, im_acc = evalf(arg, ...)` of a handler that takes
/// SymPy's tuple apart: a `ComplexInfinity` result can't be (TypeError).
fn unpack(r: Res) -> Result<Quad, Fail> {
    match r {
        Res::Val(q) => Ok(q),
        Res::Zoo => {
            Err(EvalfError::Type("cannot unpack non-iterable ComplexInfinity object".into()).into())
        }
    }
}

/// The `options` dict passed through the evaluation.
#[derive(Clone, Default)]
struct Opts {
    maxprec: Option<i64>,
    /// `maxprec` as the caller set it: a sum allows its terms less.
    allowed: i64,
    chop: Option<Chop>,
    strict: bool,
    subs: Option<std::rc::Rc<Vec<(Expr, Expr)>>>,
    /// `quad='osc'`.
    quad_osc: bool,
    cache: Vec<(Expr, Res, i64)>,
    // Per-call memoization of numerical arithmetic DAGs. Never shared across
    // evalf calls (substitutions, precision and user hooks can change).
    arithmetic: kernel::hash::ExprMap<std::collections::VecDeque<ArithmeticMemo>>,
    arithmetic_eligible: kernel::hash::ExprMap<ArithmeticEligibility>,
    /// Set for an integrand: a power whose exponent is past `2**512` is
    /// bounded instead of computed, as it would be at every node.
    integrand: bool,
    /// Whether the integrals evaluated now are known to converge.
    converges: bool,
    /// Whether a part came from `_eval_evalf` (the `KeyError` branch),
    /// whose result claims the full precision however ill-conditioned the
    /// function is there (`acoth` near 1): no error bound.
    fallback: bool,
}

// Root intervals refine over time; their intermediate rounded values can be
// history-sensitive. Keep their original frozen-prefix cache policy, including
// any arithmetic depending on them. Only immutable numerical DAGs turn over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArithmeticEligibility {
    Ineligible,
    Immutable,
    RootDependent,
}

impl ArithmeticEligibility {
    fn combine(self, other: Self) -> Self {
        match (self, other) {
            (Self::Ineligible, _) | (_, Self::Ineligible) => Self::Ineligible,
            (Self::RootDependent, _) | (_, Self::RootDependent) => Self::RootDependent,
            _ => Self::Immutable,
        }
    }
}

#[derive(Clone)]
struct ArithmeticMemo {
    prec: i64,
    maxprec: i64,
    after_maxprec: Option<i64>,
    value: Res,
}

// `_eval_evalf` is also called directly by assumptions and constructors,
// bypassing evalf's Opts. Share immutable arithmetic results only during
// that one recursive operation, keyed by the exact requested precision.
// Root isolation runs on the first visit, just as in evalf's per-call memo;
// no result survives the operation. Functions and user hooks stay live.
#[derive(Default)]
struct DirectEvalMemo {
    eligibility: Opts,
    values: kernel::hash::ExprMap<Vec<(i64, Option<Expr>)>>,
}

thread_local! {
    static DIRECT_EVAL: std::cell::RefCell<Option<DirectEvalMemo>> = const {
        std::cell::RefCell::new(None)
    };
}

struct DirectEvalScope(bool);
impl DirectEvalScope {
    fn new() -> Self {
        Self(DIRECT_EVAL.with_borrow_mut(|slot| {
            if slot.is_some() {
                false
            } else {
                *slot = Some(DirectEvalMemo::default());
                true
            }
        }))
    }
}
impl Drop for DirectEvalScope {
    fn drop(&mut self) {
        if self.0 {
            DIRECT_EVAL.with_borrow_mut(|slot| *slot = None);
        }
    }
}

// These elementary functions and Lambert W have no precision-history
// caches or user callbacks once their arguments are pure numerical arithmetic.
// Lambert W's working-precision changes are local to its PrecGuard.
fn memoizable_arithmetic_node(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Add(_)
            | Node::Mul(_)
            | Node::Pow(_)
            | Node::Func(
                Func::Sin
                    | Func::Cos
                    | Func::Tan
                    | Func::Atan
                    | Func::Log
                    | Func::Exp
                    | Func::Abs
                    | Func::Re
                    | Func::Im
                    | Func::LambertW,
                _
            )
    )
}

impl Opts {
    // Iterative and memoized: don't rewalk shared DAGs, recurse on the Rust
    // stack, or treat a closed Integral containing a callback as pure math.
    fn arithmetic_memoizable(&mut self, x: &Expr) -> bool {
        if let Some(&eligible) = self.arithmetic_eligible.get(x) {
            return eligible != ArithmeticEligibility::Ineligible;
        }
        let mut stack = vec![(x.clone(), false)];
        while let Some((e, expanded)) = stack.pop() {
            if self.arithmetic_eligible.contains_key(&e) {
                continue;
            }
            if self.arithmetic_eligible.len() >= 4096 {
                return false;
            }
            let eligible = match e.node() {
                Node::Number(_) | Node::Special(_) => ArithmeticEligibility::Immutable,
                // The substitution is the same during the whole call, except
                // for an integrand.
                Node::Symbol(_)
                    if !self.integrand
                        && self
                            .sub(&e)
                            .is_some_and(|v| matches!(v.node(), Node::Number(_))) =>
                {
                    ArithmeticEligibility::Immutable
                }
                Node::Compound(kernel::expr::Compound::CRootOf, _) if !e.has_opaque() => {
                    ArithmeticEligibility::RootDependent
                }
                _ if memoizable_arithmetic_node(&e) && !expanded => {
                    stack.push((e.clone(), true));
                    stack.extend(e.args().iter().cloned().map(|a| (a, false)));
                    continue;
                }
                _ if memoizable_arithmetic_node(&e) => {
                    e.args()
                        .iter()
                        .fold(ArithmeticEligibility::Immutable, |kind, a| {
                            kind.combine(
                                self.arithmetic_eligible
                                    .get(a)
                                    .copied()
                                    .unwrap_or(ArithmeticEligibility::Ineligible),
                            )
                        })
                }
                _ => ArithmeticEligibility::Ineligible,
            };
            self.arithmetic_eligible.insert(e, eligible);
        }
        self.arithmetic_eligible
            .get(x)
            .is_some_and(|kind| *kind != ArithmeticEligibility::Ineligible)
    }

    fn maxprec(&self) -> i64 {
        self.maxprec.unwrap_or(DEFAULT_MAXPREC)
    }

    fn sub(&self, x: &Expr) -> Option<Expr> {
        let subs = self.subs.as_ref()?;
        subs.iter().find(|(k, _)| k == x).map(|(_, v)| v.clone())
    }
}

impl Evaluator<'_> {
    /// `e.evalf(n, ...)`: `e` evaluated to `n` significant digits.
    pub fn evalf(self, e: &Expr, n: i64, options: &EvalfOptions) -> Result<Expr, EvalfError> {
        // `Subs.evalf`: `self.doit().evalf(prec, **options)`.
        if let Node::Compound(kernel::expr::Compound::Subs, _) = e.node()
            && let Ok(d) = self.doit(e)
            && d != *e
        {
            return self.evalf(&d, n, options);
        }
        let mut outer = Some(unsupported_slot().with(|c| c.borrow_mut().take()));
        let mut mine = None;
        let r = {
            // Restores the outer value also when a panic unwinds.
            let _scope = kernel::unwind::OnDrop(|| {
                if let Some(outer) = outer.take() {
                    mine =
                        unsupported_slot().with(|c| std::mem::replace(&mut *c.borrow_mut(), outer));
                }
            });
            kernel::interrupt::stoppable(|| self.evalf_top(e, n, options)).unwrap_or_else(|error| {
                // What was cut short may have left an error behind.
                let _ = kernel::build::take_pending_error();
                kernel::build::defer_error(error);
                Err(EvalfError::Value("interrupted".into()))
            })
        };
        match mine {
            Some(m) => Err(EvalfError::NotImplemented(m)),
            None => r,
        }
    }

    fn evalf_top(self, e: &Expr, n: i64, options: &EvalfOptions) -> Result<Expr, EvalfError> {
        let prec = dps_to_prec(n);
        let maxprec = prec.max((options.maxn as f64 * LG10) as i64);
        let mut o = Opts {
            maxprec: Some(maxprec),
            allowed: maxprec,
            chop: (options.chop != Chop::Off).then_some(options.chop),
            strict: options.strict,
            subs: options.subs.clone().map(std::rc::Rc::new),
            quad_osc: options.quad_osc,
            cache: Vec::new(),
            arithmetic: Default::default(),
            arithmetic_eligible: Default::default(),
            integrand: false,
            converges: false,
            fallback: false,
        };
        let unknown = || {
            if options.strict {
                Err(precision_exhausted(e))
            } else {
                Ok(match &options.subs {
                    Some(subs) => self.subs_all(e, subs),
                    None => e.clone(),
                })
            }
        };
        let result = match self.evalf_result(e, prec + OUTPUT_GUARD_BITS, &mut o) {
            Ok(r) => r,
            Err(Fail::MagnitudeUnknown) => return unknown(),
            Err(Fail::Err(err)) => return Err(err),
            Err(Fail::NotImpl) => {
                let base = match &options.subs {
                    Some(subs) => self.subs_all(e, subs),
                    None => e.clone(),
                };
                let Some(v) = self.eval_evalf(&base, prec) else {
                    return Ok(e.clone());
                };
                if !is_number(&v) {
                    return Ok(v);
                }
                match self.evalf_result(&v, prec, &mut o) {
                    Ok(r) => r,
                    Err(Fail::NotImpl) => return Ok(v),
                    Err(Fail::MagnitudeUnknown) => return unknown(),
                    Err(Fail::Err(err)) => return Err(err),
                }
            }
        };
        Ok(self.quad_expr(result, prec))
    }

    /// The value of a number as `(re, im)` at `prec` bits, or `None` when
    /// `evalf` can't compute it.
    pub fn evalf_complex(self, e: &Expr, prec: i64) -> Option<(Mpf, Mpf)> {
        let mut o = Opts {
            maxprec: Some(prec * 3),
            ..Opts::default()
        };
        match self.evalf_(e, prec, &mut o) {
            Ok(Res::Val(q)) => Some((
                q.re.unwrap_or_else(Mpf::zero),
                q.im.unwrap_or_else(Mpf::zero),
            )),
            _ => None,
        }
    }

    /// Approximate a complex value with absolute error below `2^-bits`.
    /// Root matching needs absolute, not a fixed high relative, precision.
    /// Check both component accuracy estimates and increase precision for
    /// large values or cancellation; callers can fall back if evaluation fails.
    pub fn evalf_complex_bounded(self, e: &Expr, bits: i64) -> Option<(Mpf, Mpf)> {
        let mut prec = bits.max(8) + 8;
        for _ in 0..4 {
            let mut o = Opts {
                maxprec: Some(prec * 3),
                ..Opts::default()
            };
            let Ok(Res::Val(q)) = self.evalf_(e, prec, &mut o) else {
                return None;
            };
            if o.fallback {
                return None;
            }
            // Two extra bits per component also bound the complex norm.
            let enough =
                |v: Option<&Mpf>, acc: i64| v.is_none_or(|v| fastlog(Some(v)) - acc <= -bits - 2);
            if enough(q.re.as_ref(), q.re_acc) && enough(q.im.as_ref(), q.im_acc) {
                return Some((
                    q.re.unwrap_or_else(Mpf::zero),
                    q.im.unwrap_or_else(Mpf::zero),
                ));
            }
            prec *= 2;
        }
        None
    }

    /// The SymPy expression of an evalf result, with each part a Float at
    /// the precision it was computed to.
    fn quad_expr(self, r: Res, prec: i64) -> Expr {
        let Res::Val(q) = r else { return self.zoo() };
        let re = match q.re {
            Some(re) => Coeff::from_mpf(re, prec.min(q.re_acc).max(1)).expr(self.0),
            None => self.zero(),
        };
        match q.im {
            Some(im) => {
                let im = Coeff::from_mpf(im, prec.min(q.im_acc).max(1)).expr(self.0);
                let im = self.mul_(vec![im, self.imaginary_unit()]);
                self.add_(vec![re, im])
            }
            None => re,
        }
    }

    /// `x.subs(subs)` for each pair in turn (a numeric evaluation bela
    /// lacks is reported as unsupported).
    fn subs_all(self, x: &Expr, subs: &[(Expr, Expr)]) -> Expr {
        let mut x = x.clone();
        for (a, b) in subs {
            x = match self.subs_(&x, a, b) {
                Ok(v) => v,
                Err(kernel::Error::Unsupported(m)) => {
                    evalf_unsupported(m);
                    x
                }
                Err(_) => x,
            };
        }
        x
    }

    /// `evalf(x, prec, options)`, with `chop` for the result only. In a part of
    /// `x` a small number says nothing about the size of the result:
    /// `10**20*(1/10**20)`, or a term of a sum with a factor `1/10**20`.
    fn evalf_result(self, x: &Expr, prec: i64, o: &mut Opts) -> R {
        let Some(chop) = o.chop else {
            return self.evalf_(x, prec, o);
        };
        let threshold = match chop {
            Chop::Tol(t) => {
                let p = (-3.321 * t.log10() + 2.5).round() as i64;
                if p == 3 { 2 } else { p }
            }
            _ => prec,
        };
        let strict = std::mem::replace(&mut o.strict, false);
        let maxprec = o.maxprec;
        let mut result = self.evalf_(x, prec, o);
        // A part with hardly a correct bit that is too large to drop: only more
        // precision shows whether it is zero.
        for _ in 0..3 {
            let Ok(r) = &result else { break };
            let missing = unknown_above(r, threshold);
            if !(1..=MOST_MISSING_BITS).contains(&missing) {
                break;
            }
            let more = maxprec
                .unwrap_or(DEFAULT_MAXPREC)
                .max(o.maxprec())
                .saturating_add(missing)
                .saturating_add(prec);
            if evalf_ceiling::past_precision_ceiling(more) {
                break;
            }
            o.maxprec = Some(more);
            result = self.evalf_(x, prec, o);
        }
        (o.strict, o.maxprec) = (strict, maxprec);
        let r = chop_parts(result?, threshold);
        if strict && complex_accuracy(&r) < prec {
            return Err(precision_exhausted(x).into());
        }
        Ok(r)
    }

    /// `evalf(x, prec, options)`.
    fn evalf_(self, x: &Expr, prec: i64, o: &mut Opts) -> R {
        kernel::recursion::nested(|| self.evalf_guarded(x, prec, o)).unwrap_or_else(|e| {
            // Raised as RecursionError when the result reaches the caller.
            kernel::build::defer_error(e);
            Err(Fail::Err(EvalfError::Value(
                kernel::recursion::RECURSION_MSG.into(),
            )))
        })
    }

    fn evalf_guarded(self, x: &Expr, prec: i64, o: &mut Opts) -> R {
        // Repeated subexpressions in algebraic eigenvectors otherwise evaluate
        // their CRootOf leaves many times. Only immutable numerical arithmetic
        // is memoized; symbolic expressions and user callbacks stay live.
        let memoize = (x.is_constant() || (o.subs.is_some() && !o.integrand))
            && !x.has_opaque()
            && (memoizable_arithmetic_node(x)
                || matches!(x.node(), Node::Compound(kernel::expr::Compound::CRootOf, _)))
            && o.arithmetic_memoizable(x);
        let maxprec = o.maxprec();
        if memoize {
            if let Some(hit) = o.arithmetic.get(x).and_then(|entries| {
                entries
                    .iter()
                    .find(|entry| entry.prec == prec && entry.maxprec == maxprec)
            }) {
                let value = hit.value.clone();
                o.maxprec = hit.after_maxprec;
                return Ok(value);
            }
        }
        // More digits take longer, about with the square of their number. They
        // count before the evaluation: one alone can be too much.
        bela_par::work::charge_with(|| (prec.clamp(0, 1 << 20) as usize / 256).pow(2));
        if prec > 256 && bela_par::work::stop_now() {
            return Err(Fail::NotImpl);
        }
        let r = match self.evalf_table(x, prec, o) {
            Some(r) => r?,
            None => self.evalf_fallback(x, prec, o)?,
        };
        if o.strict && complex_accuracy(&r) < prec {
            return Err(precision_exhausted(x).into());
        }
        if memoize && o.arithmetic.len() < 4096 {
            let entries = o.arithmetic.entry(x.clone()).or_default();
            // Precision escalation can fill the budget with early, cold keys.
            // Retain the same bounded capacity, but admit recent keys instead
            // of permanently disabling reuse after the first 16 precisions.
            if entries.len() == 16 {
                if o.arithmetic_eligible.get(x) != Some(&ArithmeticEligibility::Immutable) {
                    return Ok(r);
                }
                entries.pop_front();
            }
            entries.push_back(ArithmeticMemo {
                prec,
                maxprec,
                after_maxprec: o.maxprec,
                value: r.clone(),
            });
        }
        Ok(r)
    }

    /// The `evalf_table` entry for `x`, if there is one (`None` is SymPy's
    /// `KeyError`).
    fn evalf_table(self, x: &Expr, prec: i64, o: &mut Opts) -> Option<R> {
        Some(Ok(match x.node() {
            Node::Number(Number::Integer(i)) => match i.to_i64() {
                Some(0) => val(None, None, prec, 0),
                Some(1) => real(Mpf::one(), prec),
                Some(-1) => real(Mpf::none(), prec),
                _ => real(mp::from_int(i.to_big(), prec, FAST), prec),
            },
            Node::Number(Number::Rational(r)) => {
                if r.numer().is_one() && r.denom().to_i64() == Some(2) {
                    real(Mpf::half(), prec)
                } else {
                    let m = mp::from_rational(&r.numer().to_big(), &r.denom().to_big(), prec, FAST);
                    real(m.expect("nonzero denominator"), prec)
                }
            }
            Node::Number(Number::Float(f)) => real(f.mpf().clone(), prec),
            Node::Special(s) => match s {
                Special::Pi => real(ef::mpf_pi(prec, FAST), prec),
                Special::E => real(ef::mpf_e(prec, FAST), prec),
                Special::ImaginaryUnit => imag(Mpf::one(), prec),
                Special::ComplexInfinity => Res::Zoo,
                Special::NaN => real(Mpf::nan(), prec),
                _ => return None,
            },
            Node::Symbol(_) => {
                let v = o.sub(x)?;
                return Some(self.evalf_symbol(x, &v, prec, o));
            }
            Node::Func(f, args) => {
                return match f {
                    Func::Exp => Some(self.evalf_pow(&self.special(Special::E), &args[0], prec, o)),
                    Func::Sin | Func::Cos | Func::Tan => {
                        Some(self.evalf_trig(x, *f, &args[0], prec, o))
                    }
                    // evalf_log: `log(x, b, evaluate=False)` is doit() first
                    Func::Log if args.len() == 2 => {
                        Some(self.evalf_(&self.eval_log_base(&args[0], &args[1]), prec, o))
                    }
                    Func::Log => Some(self.evalf_log(&args[0], prec, o)),
                    Func::Atan => Some(self.evalf_atan(x, &args[0], prec, o)),
                    Func::Abs => Some(self.get_abs(&args[0], prec, o)),
                    Func::Re => Some(self.get_complex_part(&args[0], 0, prec, o)),
                    Func::Im => Some(self.get_complex_part(&args[0], 1, prec, o)),
                    // evalf_floor and evalf_ceiling
                    Func::Floor => Some(self.get_integer_part(&args[0], -1, o).map(|q| {
                        let (re, im, re_acc, im_acc) = q;
                        val(re, im, re_acc, im_acc)
                    })),
                    Func::Ceiling => Some(self.get_integer_part(&args[0], 1, o).map(|q| {
                        let (re, im, re_acc, im_acc) = q;
                        val(re, im, re_acc, im_acc)
                    })),
                    _ => None,
                };
            }
            // evalf_alg_num: `evalf(a.to_root(), prec, options)`, which for
            // a primitive element (coefficients `(1, 0)`) is its root.
            // (Other algebraic numbers evaluate through their class.)
            Node::Opaque(c, a)
                if c.name() == "AlgebraicNumber"
                    && a.len() >= 2
                    && matches!(a[1].node(), Node::Compound(kernel::expr::Compound::Tuple, k)
                        if k.len() == 2 && k[0].is_one() && k[1].is_zero()) =>
            {
                return Some(self.evalf_(&a[0], prec, o));
            }
            Node::Add(_) => return Some(self.evalf_add(x, prec, o)),
            Node::Mul(_) => return Some(self.evalf_mul(x, prec, o)),
            Node::Pow([b, e]) => return Some(self.evalf_pow(b, e, prec, o)),
            Node::Compound(kernel::expr::Compound::Sum, _) => {
                return Some(self.evalf_sum(x, prec, o));
            }
            Node::Compound(kernel::expr::Compound::Product, _) => {
                return Some(self.evalf_prod(x, prec, o));
            }
            Node::Compound(
                kernel::expr::Compound::Integral | kernel::expr::Compound::NonElementaryIntegral,
                _,
            ) => {
                return Some(self.evalf_integral(x, prec, o));
            }
            _ => return None,
        }))
    }

    fn evalf_symbol(self, x: &Expr, v: &Expr, prec: i64, o: &mut Opts) -> R {
        if let Some((_, r, p)) = o.cache.iter().find(|(k, _, _)| k == x) {
            if *p >= prec {
                return Ok(r.clone());
            }
        }
        let r = self.evalf_(v, prec, o)?;
        o.cache.retain(|(k, _, _)| k != x);
        o.cache.push((x.clone(), r.clone(), prec));
        Ok(r)
    }

    /// The `KeyError` branch of `evalf`: `x._eval_evalf(prec)`, split into
    /// real and imaginary parts.
    fn evalf_fallback(self, x: &Expr, prec: i64, o: &mut Opts) -> R {
        if o.integrand
            && let Node::Func(Func::Cosh | Func::Sinh, args) = x.node()
            && !matches!(args[0].node(), Node::Symbol(_))
            && let Res::Val(q) = self.evalf_(&args[0], 53, o)?
            && fastlog(q.re.as_ref()) > arithmetic::MAX_INTEGRAND_EXPONENT
        {
            return Err(Fail::NotImpl);
        }
        let x = match &o.subs {
            Some(subs) => {
                let subs: Vec<(Expr, Expr)> = subs
                    .iter()
                    .map(|(a, b)| {
                        let b = match b.as_number() {
                            Some(Number::Float(_)) => {
                                self.eval_evalf(b, prec).unwrap_or_else(|| b.clone())
                            }
                            _ => b.clone(),
                        };
                        (a.clone(), b)
                    })
                    .collect();
                self.subs_all(x, &subs)
            }
            None => x.clone(),
        };
        // A CRootOf is refined in its isolating interval to the requested
        // precision of each part, so its value is bounded.
        if !matches!(x.node(), Node::Compound(kernel::expr::Compound::CRootOf, _)) {
            o.fallback = true;
        }
        let xe = self.eval_evalf(&x, prec).ok_or(Fail::NotImpl)?;
        if matches!(xe.node(), Node::Special(Special::ComplexInfinity)) {
            return Ok(Res::Zoo);
        }
        // `re, im = xe.as_real_imag()`: symbolically, so a conjugate pair's
        // imaginary parts cancel exactly (`RootSum._eval_evalf`'s sum of
        // unexpanded complex products), then each part to mpmath.
        //
        // SymPy then raises NotImplementedError when a part still holds
        // `re`/`im` or is not a number, before converting it: without that
        // guard, converting `re(f(..))` re-enters evalf, falls back again
        // and splits the same value forever.
        let (re, im) = match self.numeric_real_imag(&xe) {
            Some(parts) => parts,
            None => {
                // `getattr(xe, "as_real_imag", None)`: only an Expr has
                // one (a Relational's `_eval_evalf` is not split).
                let has_parts = match xe.node() {
                    Node::Compound(c, _) => {
                        !c.is_boolean()
                            && !matches!(
                                c,
                                kernel::expr::Compound::Tuple
                                    | kernel::expr::Compound::TupleArg
                                    | kernel::expr::Compound::ExprCondPair
                                    | kernel::expr::Compound::Poly
                                    | kernel::expr::Compound::PurePoly
                            )
                    }
                    Node::Special(s) => !s.is_boolean(),
                    Node::Opaque(c, _) => c.is_expr(),
                    _ => true,
                };
                // An UnevaluatedExpr's parts are `re(u)`, `im(u)` (Expr's
                // default), which reach the result's parts and make SymPy
                // raise NotImplementedError below; skip the split, which is
                // slow here for such trees (a curve's `_eval_evalf` with
                // Float arguments squares an `UnevaluatedExpr`).
                let unevaluated = kernel::traverse::post_order(std::slice::from_ref(&xe))
                    .iter()
                    .any(|n| {
                        matches!(
                            n.node(),
                            Node::Compound(kernel::expr::Compound::UnevaluatedExpr, _)
                        )
                    });
                if !has_parts || unevaluated {
                    return Err(Fail::NotImpl);
                }
                let (re, im) = self.as_real_imag(&xe, true, None).ok_or(Fail::NotImpl)?;
                let has_re_im = |p: &Expr| {
                    kernel::traverse::post_order(std::slice::from_ref(p))
                        .iter()
                        .any(|n| matches!(n.node(), Node::Func(Func::Re | Func::Im, _)))
                };
                if has_re_im(&re) || has_re_im(&im) {
                    return Err(Fail::NotImpl);
                }
                (re, im)
            }
        };
        let part = |p: &Expr| -> Result<Option<Mpf>, Fail> {
            if p.as_number().is_some_and(Number::is_zero) {
                return Ok(None);
            }
            if !kernel::assume::is_number(p) {
                return Err(Fail::NotImpl);
            }
            match self.to_mpmath(p, prec, false) {
                Some(MpNum::R(m)) => Ok(Some(m)),
                _ => Err(Fail::NotImpl),
            }
        };
        // A function's value has the precision that its accuracy allows: one
        // bit when it may be anything.
        let accuracy = |p: &Expr| match p.as_number() {
            Some(Number::Float(f)) if f.prec() <= 1 => -1,
            Some(Number::Float(f)) => f.prec().min(prec),
            _ => prec,
        };
        let (re_acc, im_acc) = (accuracy(&re), accuracy(&im));
        Ok(val(part(&re)?, part(&im)?, re_acc, im_acc))
    }

    /// `x._eval_evalf(prec)`.
    pub fn eval_evalf(self, x: &Expr, prec: i64) -> Option<Expr> {
        if x.args().is_empty() {
            return self.eval_evalf_level(x, prec);
        }
        kernel::recursion::nested_or(|| None, || self.eval_evalf_level(x, prec))
    }

    fn eval_evalf_level(self, x: &Expr, prec: i64) -> Option<Expr> {
        // Numerical failures are sticky until the enclosing Result boundary.
        // In particular, an associative evaluation must not start evaluating
        // later factors after an earlier one has raised: they can be far
        // more expensive (or replace a precise error with a resource failure).
        if kernel::build::deferred_error_pending() {
            return None;
        }
        if !(memoizable_arithmetic_node(x)
            || matches!(x.node(), Node::Compound(kernel::expr::Compound::CRootOf, _)))
        {
            return self.eval_evalf_uncached(x, prec);
        }
        let _scope = DirectEvalScope::new();
        let eligible = DIRECT_EVAL
            .with_borrow_mut(|slot| slot.as_mut().unwrap().eligibility.arithmetic_memoizable(x));
        if !eligible {
            return self.eval_evalf_uncached(x, prec);
        }
        if let Some(hit) = DIRECT_EVAL.with_borrow(|slot| {
            slot.as_ref().unwrap().values.get(x).and_then(|entries| {
                entries
                    .iter()
                    .find(|(p, _)| *p == prec)
                    .map(|(_, v)| v.clone())
            })
        }) {
            return hit;
        }
        let result = self.eval_evalf_uncached(x, prec);
        DIRECT_EVAL.with_borrow_mut(|slot| {
            let memo = slot.as_mut().unwrap();
            if memo.values.len() < 4096 {
                let entries = memo.values.entry(x.clone()).or_default();
                if entries.len() < 16 {
                    entries.push((prec, result.clone()));
                }
            }
        });
        result
    }
}

/// `has(Symbol, AppliedUndef)`.
fn has_symbolic(e: &Expr) -> bool {
    kernel::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|s| match s.node() {
            Node::Symbol(_) => true,
            Node::Apply(h, _) => h.is_undefined(),
            _ => false,
        })
}

fn is_half(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Rational(r)) if r.numer().is_one() && r.denom().to_i64() == Some(2))
}

/// `int(math.log2(abs(p)))`.
fn log2_floor(p: &Int) -> i64 {
    let a = p.abs();
    match num_traits::ToPrimitive::to_f64(&a) {
        Some(f) if f.is_finite() => f.log2() as i64,
        _ => bitcount(&a) - 1,
    }
}

trait Mod4 {
    fn mod_floor_4(&self) -> i64;
}

impl Mod4 for Int {
    fn mod_floor_4(&self) -> i64 {
        let r = self % Int::from(4);
        let r = num_traits::ToPrimitive::to_i64(&r).expect("small");
        if r < 0 { r + 4 } else { r }
    }
}
/// Test support for the polynomial tools (which build `CRootOf` nodes the
/// kernel cannot): checks of the private per-call arithmetic memo, run on a
/// root the caller constructs. Panics when a check fails.
#[doc(hidden)]
pub mod test_probe {
    use super::*;

    /// `root + 1` evaluated at increasing precisions keeps the memo entries
    /// classified root-dependent, bounded at 16 per node, and a later root
    /// refinement does not replace the earlier rounded results.
    pub fn root_dependent_dags_keep_original_prefix_and_rounding_history(c: &Context, root: &Expr) {
        let c = Evaluator(c);
        let root = root.clone();
        let e = c.add_(vec![root.clone(), c.one()]);
        let mut memo = Opts::default();
        let mut prefix = vec![];
        for prec in 15..40 {
            let value = c.evalf_(&e, prec, &mut memo).unwrap();
            if prec < 31 {
                prefix.push((prec, c.quad_expr(value, prec)));
            }
        }
        for node in [&root, &e] {
            assert_eq!(
                memo.arithmetic_eligible.get(node),
                Some(&ArithmeticEligibility::RootDependent)
            );
            let entries = &memo.arithmetic[node];
            assert_eq!(entries.len(), 16);
        }
        assert!(memo.arithmetic[&e].iter().all(|entry| entry.prec < 31));
        // A later root refinement must not replace the earlier rounded results
        // retained by the old cache policy.
        for (prec, expected) in prefix {
            let actual = c.evalf_(&e, prec, &mut memo).unwrap();
            assert_eq!(c.quad_expr(actual, prec), expected);
        }
    }
}

#[cfg(test)]
mod arithmetic_memo_tests;

#[cfg(test)]
mod bounded_complex_tests;

#[path = "evalf_api.rs"]
mod api;

mod elementary_functions;
#[path = "evalf_hypsum.rs"]
mod evalf_hypsum;
#[path = "evalf_integral.rs"]
mod evalf_integral;
#[path = "quadosc.rs"]
mod quadosc;

/// Install the numerical evaluator. Full-engine frontends install it before
/// constructing expressions; scalar-only kernel callers do not need it.
pub fn install() {
    kernel::build::evalf::install(service);
}

pub(crate) fn service(ctx: &Context, request: EvalfRequest<'_>) {
    let _values = mpmath::ValuesScope::new();
    let cx = Evaluator(ctx);
    match request {
        EvalfRequest::Evalf(e, n, options, out) => *out = Some(cx.evalf(e, n, options)),
        EvalfRequest::Complex(e, prec, out) => *out = Some(cx.evalf_complex(e, prec)),
        EvalfRequest::Bounded(e, bits, out) => *out = Some(cx.evalf_complex_bounded(e, bits)),
        EvalfRequest::Direct(e, prec, out) => *out = Some(cx.eval_evalf(e, prec)),
        EvalfRequest::Mpmath(e, prec, allow_ints, out) => {
            *out = Some(cx.to_mpmath(e, prec, allow_ints))
        }
        EvalfRequest::Parts(e, prec, options, out) => *out = Some(cx.evalf_parts(e, prec, options)),
        EvalfRequest::IntegerParts(e, no, options, out) => {
            *out = Some(cx.get_integer_part_parts(e, no, options))
        }
        EvalfRequest::IntegerInts(e, no, out) => *out = Some(cx.integer_part_ints(e, no)),
    }
}
